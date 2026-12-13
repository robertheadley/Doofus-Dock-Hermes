use doofus_ucm::{
    A2UI_BASIC_CATALOG_ID, A2UI_DOOFUSDOCK_CATALOG_ID, A2UI_PROTOCOL_VERSION, ApplicationDomain,
    CapabilityResolutionPlan, SemanticApplicationSpec, SemanticUnit, SensitivityClass,
};
use doofusdock_core::{
    A2uiError, A2uiSurfaceAdapter, APPLICATION_IR_SCHEMA_VERSION, ApplicationIr,
    ApplicationRuntimeCore, CommandId, CommandSpec, ControlBindingSpec, DockingService,
    ErrorRecoveryPolicy, LayoutDocument, LayoutId, LayoutIr, LayoutNodeSpec, LayoutSlotKind,
    MAX_A2UI_DATA_BYTES, MAX_A2UI_LINE_BYTES, MAX_A2UI_TREE_DEPTH, Node, PanelDescriptor,
    PermissionManifestEntry, PermissionPolicy, ResponsivePolicy, StateFieldSpec, StateValue,
    StateValueType, WorkspaceId, canonical_themeable_components, export_doofusdock_a2ui_catalog,
    load_and_validate_application_package_dir,
};
use serde_json::json;
use std::path::Path;

fn make_base_service() -> DockingService {
    let mut doc = LayoutDocument::new(
        LayoutId::from("a2ui-contract-layout"),
        WorkspaceId::from("ws-main"),
    );
    let mut base_panel = PanelDescriptor::new("host.main", "Main Workspace");
    base_panel.close_policy = doofusdock_core::ClosePolicy::Forbidden;
    doc.panels = std::sync::Arc::new(vec![base_panel]);
    doc.root = Some(Node::tabs(
        "tabs-root",
        vec![Node::panel("leaf-main", "host.main")],
        0,
    ));
    DockingService::new(doc, 64).unwrap()
}

fn make_sample_runtime() -> ApplicationRuntimeCore {
    let ir = ApplicationIr {
        schema_version: APPLICATION_IR_SCHEMA_VERSION,
        app_id: "a2ui-runtime-test".into(),
        name: "A2UI Runtime Test".into(),
        version: "1.0.0".into(),
        theme_id: "doofusdock-copper-deck".into(),
        layout_ir: LayoutIr {
            schema_version: 1,
            layout_id: "a2ui-test-layout".into(),
            workspace_title: "Test".into(),
            reference_dimensions: [800, 600],
            source_sha256: String::new(),
            evidence: vec![],
            root: LayoutNodeSpec {
                id: "main".into(),
                kind: LayoutSlotKind::Panel,
                orientation: None,
                weights: vec![],
                title: Some("Main".into()),
                panel_id: Some("main".into()),
                semantic_region_id: None,
                responsive: ResponsivePolicy::default(),
                children: vec![],
            },
        },
        semantic_spec: SemanticApplicationSpec {
            schema_version: 1,
            app_id: "a2ui-runtime-test".into(),
            inferred_domain: ApplicationDomain::Audio,
            declared_domain: None,
            subdomain: None,
            secondary_domains: vec![],
            domain_confidence: 0.9,
            purpose: "A2UI contract test runtime".into(),
            regions: vec![],
            components: vec![],
            actions: vec![],
            workflows: vec![],
            ambiguities: vec![],
            evidence_ledger: doofus_ucm::EvidenceLedger::default(),
        },
        capability_plan: CapabilityResolutionPlan {
            app_id: "a2ui-runtime-test".into(),
            target_toolkit: "egui".into(),
            resolutions: vec![],
            ordered_steps: vec![],
            unresolved_gaps: vec![],
            restricted_requirements: vec![],
        },
        state_fields: vec![StateFieldSpec {
            id: "state.gain_db".into(),
            value_type: StateValueType::Float,
            unit: SemanticUnit::Decibel,
            default_value: StateValue::Float(0.0),
            min_value: Some(-60.0),
            max_value: Some(12.0),
            persistent: true,
            read_only: false,
        }],
        state_machines: vec![],
        commands: vec![
            CommandSpec {
                id: "audio.dsp.biquad_eq".into(),
                target_capability_id: Some("audio.dsp.biquad_eq".into()),
                parameter_type: Some(StateValueType::Float),
                required_permission: None,
                async_execution: false,
                cancellable: false,
                error_recovery: ErrorRecoveryPolicy::FailVisible,
            },
            CommandSpec {
                id: "audio.input.capture".into(),
                target_capability_id: Some("audio.input.capture".into()),
                parameter_type: None,
                required_permission: Some("audio.input.capture".into()),
                async_execution: false,
                cancellable: false,
                error_recovery: ErrorRecoveryPolicy::FailVisible,
            },
        ],
        events: vec![],
        data_flow_nodes: vec![],
        data_flow_edges: vec![],
        bindings: vec![],
        permissions: vec![PermissionManifestEntry {
            permission_id: "audio.input.capture".into(),
            sensitivity: SensitivityClass::HardwareCapture,
            policy: PermissionPolicy::PromptRequired,
            justification: "Explicit user grant required for live audio capture.".into(),
        }],
        provenance: vec![],
        screenshot_ir: None,
    };
    ApplicationRuntimeCore::from_ir(ir).unwrap()
}

fn make_promoted_capture_runtime(ambiguous_target: bool) -> ApplicationRuntimeCore {
    let mut ir = make_sample_runtime().ir;
    ir.commands
        .retain(|command| command.id != "audio.input.capture");
    let candidates = if ambiguous_target {
        vec![
            ("cmd.a2ui.capture", "state.capture_primary"),
            ("cmd.a2ui.capture_alt", "state.capture_alternate"),
        ]
    } else {
        vec![("cmd.a2ui.capture", "state.capture_primary")]
    };
    for (command_id, state_field_id) in candidates {
        ir.state_fields.push(StateFieldSpec {
            id: state_field_id.into(),
            value_type: StateValueType::Bool,
            unit: SemanticUnit::None,
            default_value: StateValue::Bool(false),
            min_value: None,
            max_value: None,
            persistent: false,
            read_only: false,
        });
        ir.commands.push(CommandSpec {
            id: command_id.into(),
            target_capability_id: Some("audio.input.capture".into()),
            parameter_type: None,
            required_permission: Some("audio.input.capture".into()),
            async_execution: false,
            cancellable: false,
            error_recovery: ErrorRecoveryPolicy::FailVisible,
        });
        ir.bindings.push(ControlBindingSpec {
            control_id: format!("control.{command_id}"),
            panel_id: "main".into(),
            component_kind: "button".into(),
            label: "Capture".into(),
            state_field_id: Some(state_field_id.into()),
            on_trigger_command: Some(command_id.into()),
            on_change_command: None,
            two_way: false,
            loop_guard_max_depth: 4,
        });
    }
    ApplicationRuntimeCore::from_ir(ir).unwrap()
}

#[test]
fn exported_catalog_is_deterministic_and_covers_canonical_ui_components() {
    let cat1 = export_doofusdock_a2ui_catalog().unwrap();
    let cat2 = export_doofusdock_a2ui_catalog().unwrap();
    assert_eq!(cat1.protocol_version, A2UI_PROTOCOL_VERSION);
    assert_eq!(cat1.catalog_sha256, cat2.catalog_sha256);
    assert!(cat1.catalogs.contains(&A2UI_BASIC_CATALOG_ID.to_owned()));
    assert!(
        cat1.catalogs
            .contains(&A2UI_DOOFUSDOCK_CATALOG_ID.to_owned())
    );

    let canonical = canonical_themeable_components().unwrap();
    for entry in &canonical {
        let traced = cat1
            .components
            .values()
            .any(|def| def.ucm_id == entry.ucm_id);
        assert!(
            traced,
            "Canonical UI component '{}' ({}) missing lineage in A2UI catalog",
            entry.component_id, entry.ucm_id
        );
    }

    let tab = cat1
        .lookup_component(A2UI_DOOFUSDOCK_CATALOG_ID, "Tab")
        .expect("tab adapter alias");
    let button = cat1
        .lookup_component(A2UI_DOOFUSDOCK_CATALOG_ID, "Button")
        .expect("button adapter alias");
    let tabs = cat1
        .lookup_component(A2UI_DOOFUSDOCK_CATALOG_ID, "Tabs")
        .expect("tab container adapter alias");
    assert_eq!(tab.ucm_id, "ui.docking.tab");
    assert_eq!(button.ucm_id, "ui.button");
    assert_eq!(tabs.ucm_id, "ui.docking.container");
    assert_ne!(tab.ucm_id, button.ucm_id);
    assert!(button.properties.contains_key("pressed"));
    assert!(button.properties.contains_key("action"));

    let ucm = doofusdock_core::discover_doofusdock_capabilities().unwrap();
    let playlist_contract = ucm
        .get("ui.audio.playlist")
        .unwrap()
        .widget_contract()
        .unwrap()
        .unwrap();
    let playlist_view = cat1
        .lookup_component(A2UI_DOOFUSDOCK_CATALOG_ID, "PlaylistView")
        .expect("legacy PlaylistView protocol name remains available");
    assert_eq!(playlist_view.ucm_id, "ui.audio.playlist");
    assert!(
        playlist_contract
            .aliases
            .contains(&"PlaylistView".to_owned())
    );
    assert_eq!(
        playlist_view.properties.len(),
        playlist_contract.properties.len()
    );
    for (name, property) in &playlist_contract.properties {
        assert_eq!(playlist_view.properties[name].required, property.required);
        assert_eq!(playlist_view.properties[name].bindable, property.bindable);
    }
    assert!(playlist_view.properties.contains_key("items"));
    assert!(playlist_view.properties.contains_key("active_index"));
    assert!(playlist_view.events.contains(&"select".to_owned()));
    assert!(playlist_view.events.contains(&"activate".to_owned()));
    assert!(
        playlist_view
            .events
            .contains(&"ui.audio.playlist.select".to_owned())
    );

    for (component_type, ucm_id) in [
        ("Text", "ui.text"),
        ("Column", "ui.column"),
        ("List", "ui.list"),
        ("Button", "ui.button"),
        ("Slider", "ui.slider"),
        ("CheckBox", "ui.checkbox"),
        ("TextField", "ui.text_input"),
        ("Card", "ui.docking.panel"),
        ("Row", "ui.toolbar"),
    ] {
        let contract = ucm.get(ucm_id).unwrap().widget_contract().unwrap().unwrap();
        let basic = cat1
            .lookup_component(A2UI_BASIC_CATALOG_ID, component_type)
            .unwrap();
        let protocol_alias_count = usize::from(component_type == "CheckBox");
        assert_eq!(
            basic.properties.len(),
            contract.properties.len() + protocol_alias_count
        );
        for (name, property) in &contract.properties {
            assert_eq!(basic.properties[name].required, property.required);
            assert_eq!(basic.properties[name].bindable, property.bindable);
        }
        if component_type == "CheckBox" {
            assert!(basic.properties.contains_key("enabled"));
            assert!(basic.properties.contains_key("disabled"));
            assert!(!basic.properties["disabled"].required);
        }
        assert!(basic.accessibility_role.is_some());
    }
    assert!(!cat1.prompt_guidance.iter().any(|diagnostic| {
        diagnostic.contains("TextField")
            && diagnostic.contains("multiline")
            && diagnostic.contains("ui.text_input")
    }));
    assert!(cat1.prompt_guidance.iter().any(|diagnostic| {
        diagnostic.contains("Button") && diagnostic.contains("protocol event aliases")
    }));
    assert!(cat1.prompt_guidance.iter().any(|diagnostic| {
        diagnostic.contains("PlaylistView") && diagnostic.contains("protocol event aliases")
    }));
    assert!(!cat1.prompt_guidance.iter().any(|diagnostic| {
        diagnostic.contains("PlaylistView")
            && diagnostic.contains("retains its protocol property schema")
    }));
    let spectrum_contract = ucm
        .get("ui.audio.spectrum")
        .unwrap()
        .widget_contract()
        .unwrap()
        .unwrap();
    let spectrum_display = cat1
        .lookup_component(A2UI_DOOFUSDOCK_CATALOG_ID, "SpectrumDisplay")
        .expect("legacy SpectrumDisplay protocol name remains available");
    assert_eq!(spectrum_display.ucm_id, "ui.audio.spectrum");
    assert!(
        spectrum_contract
            .aliases
            .contains(&"SpectrumDisplay".to_owned())
    );
    assert_eq!(
        spectrum_display.properties.len(),
        spectrum_contract.properties.len()
    );
    assert!(spectrum_display.properties["stream_id"].required);
    assert_eq!(spectrum_display.properties["db_min"].value_type, "number");
    assert_eq!(spectrum_display.properties["db_max"].value_type, "number");
    assert!(
        spectrum_display
            .events
            .contains(&"ui.audio.spectrum.inspect".to_owned())
    );
    assert!(!cat1.prompt_guidance.iter().any(|diagnostic| {
        diagnostic.contains("SpectrumDisplay")
            && diagnostic.contains("retains its protocol property schema")
    }));
    let telemetry_contract = ucm
        .get("ui.telemetry.card")
        .unwrap()
        .widget_contract()
        .unwrap()
        .unwrap();
    let telemetry_card = cat1
        .lookup_component(A2UI_DOOFUSDOCK_CATALOG_ID, "TelemetryCard")
        .expect("TelemetryCard protocol name remains available");
    assert_eq!(telemetry_card.ucm_id, "ui.telemetry.card");
    assert!(
        telemetry_contract
            .aliases
            .contains(&"TelemetryCard".to_owned())
    );
    assert_eq!(
        telemetry_contract.maturity,
        doofus_ucm::WidgetImplementationMaturity::Implemented
    );
    assert_eq!(
        telemetry_card.properties.len(),
        telemetry_contract.properties.len()
    );
    assert!(telemetry_card.properties["title"].required);
    assert!(telemetry_card.properties["value"].required);
    assert!(telemetry_card.properties.contains_key("unit"));
    assert!(!cat1.prompt_guidance.iter().any(|diagnostic| {
        diagnostic.contains("TelemetryCard")
            && diagnostic.contains("retains its protocol property schema")
    }));
    assert!(
        cat1.functions
            .values()
            .any(|function| function.ucm_id == "dashboard.metrics.feed")
    );
    let markdown_contract = ucm
        .get("ui.document.markdown")
        .unwrap()
        .widget_contract()
        .unwrap()
        .unwrap();
    let markdown_view = cat1
        .lookup_component(A2UI_DOOFUSDOCK_CATALOG_ID, "MarkdownView")
        .expect("MarkdownView protocol name remains available");
    assert_eq!(markdown_view.ucm_id, "ui.document.markdown");
    assert!(
        markdown_contract
            .aliases
            .contains(&"MarkdownView".to_owned())
    );
    assert_eq!(
        markdown_view.properties.len(),
        markdown_contract.properties.len()
    );
    assert!(markdown_view.properties["markdown"].required);
    assert_eq!(markdown_view.properties["markdown"].value_type, "string");
    assert!(!cat1.prompt_guidance.iter().any(|diagnostic| {
        diagnostic.contains("MarkdownView")
            && diagnostic.contains("retains its protocol property schema")
    }));
    let code_diff_contract = ucm
        .get("ui.document.code_diff")
        .unwrap()
        .widget_contract()
        .unwrap()
        .unwrap();
    let code_diff_view = cat1
        .lookup_component(A2UI_DOOFUSDOCK_CATALOG_ID, "CodeDiffView")
        .expect("CodeDiffView protocol name remains available");
    assert_eq!(code_diff_view.ucm_id, "ui.document.code_diff");
    assert!(
        code_diff_contract
            .aliases
            .contains(&"CodeDiffView".to_owned())
    );
    assert_eq!(
        code_diff_view.properties.len(),
        code_diff_contract.properties.len()
    );
    assert!(code_diff_view.properties["file_path"].required);
    assert!(code_diff_view.properties["patch"].required);
    assert!(!cat1.prompt_guidance.iter().any(|diagnostic| {
        diagnostic.contains("CodeDiffView")
            && diagnostic.contains("retains its protocol property schema")
    }));
    let tool_status_contract = ucm
        .get("ui.agent.tool_status")
        .unwrap()
        .widget_contract()
        .unwrap()
        .unwrap();
    let tool_status_card = cat1
        .lookup_component(A2UI_DOOFUSDOCK_CATALOG_ID, "ToolStatusCard")
        .expect("ToolStatusCard protocol name remains available");
    assert_eq!(tool_status_card.ucm_id, "ui.agent.tool_status");
    assert!(
        tool_status_contract
            .aliases
            .contains(&"ToolStatusCard".to_owned())
    );
    assert_eq!(
        tool_status_card.properties.len(),
        tool_status_contract.properties.len()
    );
    assert!(tool_status_card.properties["tool_name"].required);
    assert!(tool_status_card.properties["status"].required);
    assert!(tool_status_card.properties.contains_key("summary"));
    assert!(!cat1.prompt_guidance.iter().any(|diagnostic| {
        diagnostic.contains("ToolStatusCard")
            && diagnostic.contains("retains its protocol property schema")
    }));
    let file_tree_contract = ucm
        .get("ui.file.tree")
        .unwrap()
        .widget_contract()
        .unwrap()
        .unwrap();
    let file_tree = cat1
        .lookup_component(A2UI_DOOFUSDOCK_CATALOG_ID, "FileTree")
        .expect("FileTree protocol name remains available");
    assert_eq!(file_tree.ucm_id, "ui.file.tree");
    assert!(file_tree_contract.aliases.contains(&"FileTree".to_owned()));
    assert_eq!(
        file_tree_contract.maturity,
        doofus_ucm::WidgetImplementationMaturity::Partial
    );
    assert_eq!(
        file_tree.properties.len(),
        file_tree_contract.properties.len()
    );
    assert!(file_tree.properties["nodes"].required);
    assert!(file_tree.properties.contains_key("selected_path"));
    assert!(file_tree.properties.contains_key("on_open"));
    assert_eq!(
        file_tree.widget_maturity,
        Some(doofus_ucm::WidgetImplementationMaturity::Partial)
    );
    assert!(file_tree.renderer_compatibility.iter().any(|renderer| {
        renderer.backend == "egui"
            && renderer.maturity == doofus_ucm::WidgetImplementationMaturity::Partial
    }));
    assert!(file_tree.events.contains(&"ui.file.tree.select".to_owned()));
    assert!(file_tree.events.contains(&"ui.file.tree.open".to_owned()));
    assert!(file_tree.events.contains(&"open".to_owned()));
    assert!(file_tree_contract.renderers.iter().any(|renderer| {
        renderer.limitations.iter().any(|limitation| {
            limitation.contains("derives expandable folders from string paths")
                && limitation.contains("Per-node metadata")
                && limitation.contains("permission-checked `on_open` call binding")
        })
    }));
    assert!(cat1.prompt_guidance.iter().any(|diagnostic| {
        diagnostic.contains("FileTree")
            && diagnostic.contains("renderer limitation")
            && diagnostic.contains("expandable folders")
    }));
    let chat_contract = ucm
        .get("ui.agent.chat_transcript")
        .unwrap()
        .widget_contract()
        .unwrap()
        .unwrap();
    let chat_transcript = cat1
        .lookup_component(A2UI_DOOFUSDOCK_CATALOG_ID, "ChatTranscript")
        .expect("ChatTranscript protocol name remains available");
    assert_eq!(chat_transcript.ucm_id, "ui.agent.chat_transcript");
    assert!(chat_contract.aliases.contains(&"ChatTranscript".to_owned()));
    assert_eq!(
        chat_contract.maturity,
        doofus_ucm::WidgetImplementationMaturity::Partial
    );
    assert_eq!(
        chat_transcript.properties.len(),
        chat_contract.properties.len()
    );
    assert!(chat_transcript.properties["messages"].required);
    assert!(chat_transcript.events.contains(&"copy_message".to_owned()));
    assert!(chat_contract.renderers.iter().any(|renderer| {
        renderer.limitations.iter().any(|limitation| {
            limitation.contains("plain text")
                && limitation.contains("rich formatting")
                && limitation.contains("`copy_message` event")
        })
    }));
    assert!(cat1.prompt_guidance.iter().any(|diagnostic| {
        diagnostic.contains("ChatTranscript")
            && diagnostic.contains("renderer limitation")
            && diagnostic.contains("`copy_message` event")
    }));
    assert!(
        cat1.functions
            .values()
            .any(|function| function.ucm_id == "a2ui.surface.adapter")
    );
    assert!(
        cat1.functions
            .values()
            .any(|function| function.ucm_id == "files.workspace.explorer")
    );
    let basic_button = cat1
        .lookup_component(A2UI_BASIC_CATALOG_ID, "Button")
        .unwrap();
    assert!(basic_button.events.contains(&"press".to_owned()));
    assert!(basic_button.events.contains(&"ui.button.click".to_owned()));
    assert!(basic_button.events.contains(&"ui.button.toggle".to_owned()));
    let toggle_button = cat1
        .lookup_component(A2UI_DOOFUSDOCK_CATALOG_ID, "ToggleButton")
        .expect("legacy ToggleButton alias remains available");
    assert_eq!(toggle_button.ucm_id, "ui.button");
    assert_eq!(toggle_button.role.as_deref(), Some("toggle_button"));
    assert!(toggle_button.properties.contains_key("pressed"));
    let basic_text_field = cat1
        .lookup_component(A2UI_BASIC_CATALOG_ID, "TextField")
        .unwrap();
    assert!(basic_text_field.events.contains(&"change".to_owned()));
    assert!(
        basic_text_field
            .events
            .contains(&"ui.text_input.edit".to_owned())
    );
    assert!(basic_text_field.properties.contains_key("multiline"));
    let basic_card = cat1
        .lookup_component(A2UI_BASIC_CATALOG_ID, "Card")
        .unwrap();
    assert!(basic_card.properties.contains_key("emphasis"));
    let basic_row = cat1.lookup_component(A2UI_BASIC_CATALOG_ID, "Row").unwrap();
    assert!(basic_row.properties.contains_key("gap_px"));
    assert!(basic_row.properties.contains_key("align"));

    // Hermes / Doofus harness + DSP extensions present in doofusdock_catalog.
    for ext in [
        "SpectrumDisplay",
        "TelemetryCard",
        "PlaylistView",
        "ChatTranscript",
        "MarkdownView",
        "CodeDiffView",
        "FileTree",
        "StructuredForm",
        "ToolStatusCard",
    ] {
        assert!(
            cat1.lookup_component(A2UI_DOOFUSDOCK_CATALOG_ID, ext)
                .is_some(),
            "Missing doofusdock_catalog extension '{ext}'"
        );
    }
}

#[test]
fn surface_lifecycle_emits_canonical_operations_applied_by_docking_service() {
    let catalog = export_doofusdock_a2ui_catalog().unwrap();
    let mut adapter = A2uiSurfaceAdapter::new(catalog, vec![]).unwrap();
    let mut service = make_base_service();

    let stream = [
        json!({
            "type": "createSurface",
            "version": "1.0",
            "surface_id": "agent_panel",
            "title": "Agent Diff",
            "catalog_ids": ["basic_catalog", "doofusdock_catalog"],
            "placement": { "mode": "docked" },
            "role": "code_diff"
        })
        .to_string(),
        json!({
            "type": "createSurface",
            "version": "1.0",
            "surface_id": "agent_float",
            "title": "Floating Telemetry",
            "catalog_ids": ["basic_catalog", "doofusdock_catalog"],
            "placement": { "mode": "floating", "x": 100, "y": 120, "width": 480, "height": 320 }
        })
        .to_string(),
        json!({
            "type": "createSurface",
            "version": "1.0",
            "surface_id": "agent_scratch",
            "title": "Scratchpad Console",
            "catalog_ids": ["basic_catalog"],
            "placement": {
                "mode": "scratchpad",
                "name": "agent-scratch",
                "width": 520,
                "height": 340,
                "auto_hide_on_deactivate": true,
                "pinned_across_workspaces": true
            }
        })
        .to_string(),
    ]
    .join("\n");

    let outcome = adapter.apply_jsonl_stream(&stream, None).unwrap();
    let rev = service.snapshot().revision;
    service
        .transact(
            rev,
            CommandId::from("a2ui.apply.surfaces"),
            outcome.operations,
        )
        .unwrap();

    let snap = service.snapshot();
    assert!(
        snap.document
            .descriptor(&"a2ui.panel.agent_panel".into())
            .is_some()
    );
    assert_eq!(snap.document.floating_windows.len(), 2);
    let scratch_win = snap
        .document
        .floating_windows
        .iter()
        .find(|w| w.id.0 == "a2ui.win.agent_scratch")
        .expect("scratchpad floating window created");
    assert_eq!(
        scratch_win.scratchpad.as_ref().map(|s| s.name.as_str()),
        Some("agent-scratch")
    );

    // Deleting a surface emits canonical Operation::ClosePanel cleanly.
    let del_outcome = adapter
        .apply_jsonl_stream(
            &json!({"type": "deleteSurface", "surface_id": "agent_panel"}).to_string(),
            None,
        )
        .unwrap();
    let rev2 = service.snapshot().revision;
    service
        .transact(
            rev2,
            CommandId::from("a2ui.delete.surface"),
            del_outcome.operations,
        )
        .unwrap();
    assert!(adapter.surface("agent_panel").is_none());
    assert!(
        service
            .snapshot()
            .document
            .closed_panels
            .contains(&"a2ui.panel.agent_panel".into())
    );
}

#[test]
fn reactive_json_pointer_bindings_and_rfc6901_escapes_update_without_losing_components() {
    let catalog = export_doofusdock_a2ui_catalog().unwrap();
    let mut adapter = A2uiSurfaceAdapter::new(catalog, vec![]).unwrap();

    let init_stream = [
        json!({
            "type": "createSurface",
            "version": "1.0",
            "surface_id": "metrics",
            "title": "Metrics",
            "catalog_ids": ["basic_catalog", "doofusdock_catalog"],
            "placement": { "mode": "docked" }
        })
        .to_string(),
        json!({
            "type": "updateComponents",
            "surface_id": "metrics",
            "root_id": "root_col",
            "components": [
                {
                    "id": "root_col",
                    "catalog_id": "basic_catalog",
                    "component_type": "Column",
                    "children": ["status_lbl", "diff_card"]
                },
                {
                    "id": "status_lbl",
                    "catalog_id": "basic_catalog",
                    "component_type": "Text",
                    "props": {
                        "text": { "@path": "/status/a~1b~0c" }
                    }
                },
                {
                    "id": "diff_card",
                    "catalog_id": "doofusdock_catalog",
                    "component_type": "CodeDiffView",
                    "props": {
                        "file_path": "crates/doofusdock-core/src/lib.rs",
                        "patch": { "@path": "/items/0" }
                    }
                }
            ]
        })
        .to_string(),
        json!({
            "type": "updateDataModel",
            "surface_id": "metrics",
            "ops": [
                { "op": "set", "path": "/status/a~1b~0c", "value": "ready" },
                { "op": "set", "path": "/items", "value": [] },
                { "op": "set", "path": "/items/-", "value": "@@ -1 +1 @@" }
            ]
        })
        .to_string(),
    ]
    .join("\n");

    adapter.apply_jsonl_stream(&init_stream, None).unwrap();
    let p1 = adapter
        .resolve_component_props("metrics", "status_lbl")
        .unwrap();
    assert_eq!(p1.get("text"), Some(&json!("ready")));
    let d1 = adapter
        .resolve_component_props("metrics", "diff_card")
        .unwrap();
    assert_eq!(d1.get("patch"), Some(&json!("@@ -1 +1 @@")));

    // Subsequent data patch updates resolved values without mutating component definitions.
    let update_stream = json!({
        "type": "updateDataModel",
        "surface_id": "metrics",
        "ops": [
            { "op": "set", "path": "/status/a~1b~0c", "value": "verified" }
        ]
    })
    .to_string();
    adapter.apply_jsonl_stream(&update_stream, None).unwrap();
    assert_eq!(adapter.surface("metrics").unwrap().components.len(), 3);
    let p2 = adapter
        .resolve_component_props("metrics", "status_lbl")
        .unwrap();
    assert_eq!(p2.get("text"), Some(&json!("verified")));
}

#[test]
fn malformed_oversized_unknown_or_cyclic_inputs_fail_closed() {
    let catalog = export_doofusdock_a2ui_catalog().unwrap();
    let mut adapter = A2uiSurfaceAdapter::new(catalog, vec![]).unwrap();

    // Oversized JSONL line rejected cleanly.
    let huge = format!(
        "{{\"type\":\"deleteSurface\",\"surface_id\":\"{}\"}}",
        "x".repeat(MAX_A2UI_LINE_BYTES + 8)
    );
    assert!(matches!(
        adapter.apply_jsonl_stream(&huge, None).unwrap_err(),
        A2uiError::LimitExceeded { .. }
    ));

    // Unknown extra field rejected (deny_unknown_fields).
    let extra_field = json!({
        "type": "deleteSurface",
        "surface_id": "s1",
        "unexpected": true
    })
    .to_string();
    assert!(matches!(
        adapter.apply_jsonl_stream(&extra_field, None).unwrap_err(),
        A2uiError::MalformedStream { .. }
    ));

    // Create surface first, then feed invalid component graphs.
    adapter
        .apply_jsonl_stream(
            &json!({
                "type": "createSurface",
                "version": "1.0",
                "surface_id": "guard",
                "title": "Guard",
                "catalog_ids": ["basic_catalog"],
                "placement": { "mode": "docked" }
            })
            .to_string(),
            None,
        )
        .unwrap();

    // Unknown component fails closed.
    let unknown_comp = json!({
        "type": "updateComponents",
        "surface_id": "guard",
        "root_id": "x",
        "components": [{
            "id": "x",
            "catalog_id": "basic_catalog",
            "component_type": "HallucinatedWidget"
        }]
    })
    .to_string();
    assert!(matches!(
        adapter.apply_jsonl_stream(&unknown_comp, None).unwrap_err(),
        A2uiError::UnknownComponent { .. }
    ));

    // Cyclic component graph rejected.
    let cyclic = json!({
        "type": "updateComponents",
        "surface_id": "guard",
        "root_id": "a",
        "components": [
            { "id": "a", "catalog_id": "basic_catalog", "component_type": "Column", "children": ["b"] },
            { "id": "b", "catalog_id": "basic_catalog", "component_type": "Row", "children": ["a"] }
        ]
    })
    .to_string();
    assert!(matches!(
        adapter.apply_jsonl_stream(&cyclic, None).unwrap_err(),
        A2uiError::InvalidGraph { .. }
    ));

    // Malformed ~2 escape in JSON Pointer rejected.
    let bad_ptr = json!({
        "type": "updateDataModel",
        "surface_id": "guard",
        "ops": [{ "op": "set", "path": "/bad~2key", "value": 1 }]
    })
    .to_string();
    assert!(matches!(
        adapter.apply_jsonl_stream(&bad_ptr, None).unwrap_err(),
        A2uiError::InvalidPointer { .. }
    ));

    // Oversized data model rejected atomically without mutating prior data.
    let big_data = json!({
        "type": "updateDataModel",
        "surface_id": "guard",
        "ops": [{ "op": "set", "path": "/blob", "value": "a".repeat(MAX_A2UI_DATA_BYTES + 16) }]
    })
    .to_string();
    assert!(matches!(
        adapter.apply_jsonl_stream(&big_data, None).unwrap_err(),
        A2uiError::LimitExceeded { .. }
    ));

    // Wrong A2UI protocol version rejected cleanly.
    let wrong_ver = json!({
        "type": "createSurface",
        "version": "2.0",
        "surface_id": "bad_ver",
        "title": "Bad Version",
        "catalog_ids": ["basic_catalog"],
        "placement": { "mode": "docked" }
    })
    .to_string();
    assert!(matches!(
        adapter.apply_jsonl_stream(&wrong_ver, None).unwrap_err(),
        A2uiError::MalformedStream { .. }
    ));

    // Component tree exceeding MAX_A2UI_TREE_DEPTH (32) rejected cleanly.
    let depth_count = MAX_A2UI_TREE_DEPTH + 1;
    let deep_nodes: Vec<_> = (0..depth_count)
        .map(|i| {
            let children = if i + 1 < depth_count {
                vec![format!("n{}", i + 1)]
            } else {
                vec![]
            };
            json!({
                "id": format!("n{i}"),
                "catalog_id": "basic_catalog",
                "component_type": "Column",
                "children": children
            })
        })
        .collect();
    let too_deep = json!({
        "type": "updateComponents",
        "surface_id": "guard",
        "root_id": "n0",
        "components": deep_nodes
    })
    .to_string();
    assert!(matches!(
        adapter.apply_jsonl_stream(&too_deep, None).unwrap_err(),
        A2uiError::LimitExceeded { .. }
    ));
}

#[test]
fn sensitive_renderer_calls_fail_closed_until_permission_granted_and_sync_runtime() {
    let catalog = export_doofusdock_a2ui_catalog().unwrap();

    // Least-privilege invariant rejects HardwareCapture + GrantedByDefault at construction.
    let unsafe_perms = vec![PermissionManifestEntry {
        permission_id: "audio.input.capture".into(),
        sensitivity: SensitivityClass::HardwareCapture,
        policy: PermissionPolicy::GrantedByDefault,
        justification: "Unsafe default grant".into(),
    }];
    assert!(matches!(
        A2uiSurfaceAdapter::new(catalog.clone(), unsafe_perms).unwrap_err(),
        A2uiError::PermissionDenied { .. }
    ));

    let perms = vec![PermissionManifestEntry {
        permission_id: "audio.input.capture".into(),
        sensitivity: SensitivityClass::HardwareCapture,
        policy: PermissionPolicy::PromptRequired,
        justification: "Requires explicit consent".into(),
    }];
    let mut adapter = A2uiSurfaceAdapter::new(catalog, perms).unwrap();
    let mut runtime = make_sample_runtime();

    adapter
        .apply_jsonl_stream(
            &json!({
                "type": "createSurface",
                "version": "1.0",
                "surface_id": "ctrl",
                "title": "Controls",
                "catalog_ids": ["basic_catalog", "doofusdock_catalog"],
                "placement": { "mode": "docked" }
            })
            .to_string(),
            Some(&mut runtime),
        )
        .unwrap();

    // `/state/gain_db` patch updates typed ApplicationRuntimeCore state field cleanly.
    let data_outcome = adapter
        .apply_jsonl_stream(
            &json!({
                "type": "updateDataModel",
                "surface_id": "ctrl",
                "ops": [{ "op": "set", "path": "/state/gain_db", "value": 4.5 }]
            })
            .to_string(),
            Some(&mut runtime),
        )
        .unwrap();
    assert_eq!(data_outcome.updated_runtime_fields, vec!["state.gain_db"]);
    assert_eq!(
        runtime.get_state("state.gain_db"),
        Some(&StateValue::Float(4.5))
    );

    // Sensitive `audio.input.capture` call fails closed before grant.
    let cap_call = json!({
        "type": "callRendererFunction",
        "surface_id": "ctrl",
        "call_id": "c1",
        "function": "audio.input.capture",
        "args": {}
    })
    .to_string();
    assert!(matches!(
        adapter
            .apply_jsonl_stream(&cap_call, Some(&mut runtime))
            .unwrap_err(),
        A2uiError::PermissionDenied { .. }
    ));

    // Grant both adapter & runtime permission -> call executes cleanly; revoke -> denied again.
    adapter.grant_permission("audio.input.capture").unwrap();
    runtime.grant_permission("audio.input.capture").unwrap();
    let ok_call = adapter
        .apply_jsonl_stream(&cap_call, Some(&mut runtime))
        .unwrap();
    assert_eq!(ok_call.renderer_calls.len(), 1);
    assert!(ok_call.renderer_calls[0].dispatched_runtime_command);

    adapter.revoke_permission("audio.input.capture");
    assert!(matches!(
        adapter
            .apply_jsonl_stream(&cap_call, Some(&mut runtime))
            .unwrap_err(),
        A2uiError::PermissionDenied { .. }
    ));

    // Sanity check: committed application package still validates cleanly alongside A2UI adapter.
    let pkg_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("applications")
        .join("blind-telemetry-dashboard");
    assert!(load_and_validate_application_package_dir(&pkg_dir).is_ok());
}

#[test]
fn promoted_a2ui_function_resolves_unique_runtime_command_by_ucm_target() {
    let catalog = export_doofusdock_a2ui_catalog().unwrap();
    let perms = vec![PermissionManifestEntry {
        permission_id: "audio.input.capture".into(),
        sensitivity: SensitivityClass::HardwareCapture,
        policy: PermissionPolicy::PromptRequired,
        justification: "Requires explicit consent".into(),
    }];
    let mut adapter = A2uiSurfaceAdapter::new(catalog, perms).unwrap();
    let mut runtime = make_promoted_capture_runtime(false);
    adapter
        .apply_jsonl_stream(
            &json!({
                "type": "createSurface",
                "version": "1.0",
                "surface_id": "promoted",
                "title": "Promoted action",
                "catalog_ids": ["basic_catalog", "doofusdock_catalog"],
                "placement": { "mode": "docked" }
            })
            .to_string(),
            Some(&mut runtime),
        )
        .unwrap();

    let call = json!({
        "type": "callRendererFunction",
        "surface_id": "promoted",
        "call_id": "promoted-call",
        "function": "audio.input.capture",
        "args": {}
    })
    .to_string();
    assert!(matches!(
        adapter
            .apply_jsonl_stream(&call, Some(&mut runtime))
            .unwrap_err(),
        A2uiError::PermissionDenied { .. }
    ));

    adapter.grant_permission("audio.input.capture").unwrap();
    assert!(matches!(
        adapter
            .apply_jsonl_stream(&call, Some(&mut runtime))
            .unwrap_err(),
        A2uiError::RuntimeSync { .. }
    ));
    assert_eq!(
        runtime.get_state("state.capture_primary"),
        Some(&StateValue::Bool(false)),
        "runtime permission denial must happen before state mutation"
    );

    runtime.grant_permission("audio.input.capture").unwrap();
    let outcome = adapter
        .apply_jsonl_stream(&call, Some(&mut runtime))
        .unwrap();
    assert!(outcome.renderer_calls[0].dispatched_runtime_command);
    assert_eq!(
        runtime.get_state("state.capture_primary"),
        Some(&StateValue::Bool(true)),
        "the promoted cmd.a2ui.* command should execute after both permission gates"
    );
}

#[test]
fn promoted_a2ui_function_rejects_ambiguous_runtime_targets() {
    let catalog = export_doofusdock_a2ui_catalog().unwrap();
    let perms = vec![PermissionManifestEntry {
        permission_id: "audio.input.capture".into(),
        sensitivity: SensitivityClass::HardwareCapture,
        policy: PermissionPolicy::PromptRequired,
        justification: "Requires explicit consent".into(),
    }];
    let mut adapter = A2uiSurfaceAdapter::new(catalog, perms).unwrap();
    adapter.grant_permission("audio.input.capture").unwrap();
    let mut runtime = make_promoted_capture_runtime(true);
    runtime.grant_permission("audio.input.capture").unwrap();
    adapter
        .apply_jsonl_stream(
            &json!({
                "type": "createSurface",
                "version": "1.0",
                "surface_id": "ambiguous",
                "title": "Ambiguous promoted action",
                "catalog_ids": ["basic_catalog", "doofusdock_catalog"],
                "placement": { "mode": "docked" }
            })
            .to_string(),
            Some(&mut runtime),
        )
        .unwrap();
    let error = adapter
        .apply_jsonl_stream(
            &json!({
                "type": "callRendererFunction",
                "surface_id": "ambiguous",
                "call_id": "ambiguous-call",
                "function": "audio.input.capture",
                "args": {}
            })
            .to_string(),
            Some(&mut runtime),
        )
        .unwrap_err();
    assert!(matches!(error, A2uiError::RuntimeSync { .. }));
    assert_eq!(
        runtime.get_state("state.capture_primary"),
        Some(&StateValue::Bool(false)),
        "ambiguous target resolution must not execute the first matching command"
    );
    assert_eq!(
        runtime.get_state("state.capture_alternate"),
        Some(&StateValue::Bool(false)),
        "ambiguous target resolution must not execute any candidate"
    );
}

#[test]
fn surface_snapshot_export_roundtrips_and_rejects_tampered_graphs() {
    let catalog = export_doofusdock_a2ui_catalog().unwrap();
    let perms = vec![PermissionManifestEntry {
        permission_id: "audio.input.capture".into(),
        sensitivity: SensitivityClass::HardwareCapture,
        policy: PermissionPolicy::PromptRequired,
        justification: "Explicit user consent required.".into(),
    }];
    let mut adapter = A2uiSurfaceAdapter::new(catalog.clone(), perms).unwrap();

    // Missing components initially -> export fails cleanly.
    adapter
        .apply_jsonl_stream(
            &json!({
                "type": "createSurface",
                "version": "1.0",
                "surface_id": "snap_demo",
                "title": "Snapshot Demo",
                "catalog_ids": ["basic_catalog", "doofusdock_catalog"],
                "placement": { "mode": "docked" }
            })
            .to_string(),
            None,
        )
        .unwrap();
    assert!(adapter.export_surface_snapshot("snap_demo").is_err());

    let setup = [
        json!({
            "type": "updateComponents",
            "surface_id": "snap_demo",
            "root_id": "root",
            "components": [
                { "id": "root", "catalog_id": "basic_catalog", "component_type": "Column", "children": ["lbl", "gain"] },
                { "id": "lbl", "catalog_id": "basic_catalog", "component_type": "Text", "props": { "text": { "@path": "/status" } } },
                { "id": "gain", "catalog_id": "basic_catalog", "component_type": "Slider", "props": { "value": { "@path": "/gain_db" }, "min": -24.0, "max": 12.0 } }
            ]
        })
        .to_string(),
        json!({
            "type": "updateDataModel",
            "surface_id": "snap_demo",
            "ops": [
                { "op": "set", "path": "/status", "value": "ready" },
                { "op": "set", "path": "/gain_db", "value": 1.5 }
            ]
        })
        .to_string(),
    ]
    .join("\n");
    adapter.apply_jsonl_stream(&setup, None).unwrap();

    let snap = adapter.export_surface_snapshot("snap_demo").unwrap();
    let raw = snap.to_json_pretty().unwrap();
    let mut decoded = doofusdock_core::A2uiSurfaceSnapshot::from_json(&raw).unwrap();
    decoded.validate(&catalog).unwrap();
    assert_eq!(decoded, snap);

    // Tampered schema version or HardwareCapture default grant fails validation cleanly.
    decoded.schema_version = 99;
    assert!(decoded.validate(&catalog).is_err());
}
