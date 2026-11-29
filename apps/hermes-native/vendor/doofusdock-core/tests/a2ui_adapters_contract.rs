use doofusdock_core::{
    A2uiBoundValue, A2uiCallTarget, A2uiError, A2uiHostSession, A2uiHostWidgetInput, A2uiMessage,
    A2uiPlacement, A2uiSurfaceMode, CommandId, DockingService, LayoutDocument, LayoutId,
    MAX_A2UI_TREE_DEPTH, MAX_ADAPTER_INPUT_BYTES, Node, PanelDescriptor, PermissionPolicy,
    WorkspaceId, encode_a2ui_messages_jsonl, project_a2ui_surfaces_to_urne,
    translate_mcp_app_resource, translate_open_json_ui, translate_openui_lang,
    validate_a2ui_urne_projection,
};
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Arc;

fn make_service_with_root() -> DockingService {
    let mut doc = LayoutDocument::new(
        LayoutId::from("a2ui-adapters-contract"),
        WorkspaceId::from("ws-adapters"),
    );
    let mut base = PanelDescriptor::new("host.main", "Main Host");
    base.close_policy = doofusdock_core::ClosePolicy::Forbidden;
    doc.panels = Arc::new(vec![base]);
    doc.root = Some(Node::tabs(
        "tabs-root",
        vec![Node::panel("leaf-main", "host.main")],
        0,
    ));
    DockingService::new(doc, 64).unwrap()
}

#[test]
fn open_json_ui_lowers_and_executes_in_a2ui_host_session_with_bindings_and_agent_calls() {
    let payload = json!({
        "surface_id": "openjson-eq",
        "title": "Gain Inspector",
        "placement": {
            "mode": "inline",
            "conversation_id": "conv-1",
            "turn_id": "turn-4",
            "max_height_px": 240.0
        },
        "data": {
            "gain": 0.4,
            "headline": "Master Bus"
        },
        "root": {
            "id": "card",
            "kind": "card",
            "props": { "title": { "$bind": "/headline" } },
            "children": [
                {
                    "kind": "heading",
                    "props": { "text": "@path:/headline" }
                },
                {
                    "id": "gain_slider",
                    "kind": "slider",
                    "props": {
                        "label": "Gain",
                        "value": { "$bind": "/gain" },
                        "min": 0.0,
                        "max": 1.0
                    }
                },
                {
                    "id": "apply_btn",
                    "kind": "button",
                    "props": {
                        "label": "Apply Gain",
                        "action": {
                            "$call": "agent.apply_gain",
                            "args": { "gain": "@path:/gain" }
                        }
                    }
                },
                {
                    "kind": "markdown",
                    "props": { "markdown": "## Notes\nAdjusted cleanly." }
                }
            ]
        }
    })
    .to_string();

    let messages = translate_open_json_ui(&payload).expect("valid Open-JSON-UI lowers");
    let jsonl = encode_a2ui_messages_jsonl(&messages).expect("encodes to JSONL");

    let mut service = make_service_with_root();
    let mut session = A2uiHostSession::with_builtin_catalog(vec![]).unwrap();
    session
        .apply_jsonl_to_docking(
            &jsonl,
            &mut service,
            CommandId::from("cmd-openjson-1"),
            None,
        )
        .expect("host applies lowered Open-JSON-UI");

    let resolved_card = session
        .adapter()
        .resolve_component_props("openjson-eq", "card")
        .unwrap();
    assert_eq!(resolved_card.get("title"), Some(&json!("Master Bus")));

    let resolved_heading = session
        .adapter()
        .resolve_component_props("openjson-eq", "n0")
        .unwrap();
    assert_eq!(resolved_heading.get("variant"), Some(&json!("title")));
    assert_eq!(resolved_heading.get("text"), Some(&json!("Master Bus")));

    let resolved_slider = session
        .adapter()
        .resolve_component_props("openjson-eq", "gain_slider")
        .unwrap();
    assert_eq!(resolved_slider.get("value"), Some(&json!(0.4)));

    // Mutate data model via widget input and dispatch the lowered $call to the agent queue.
    session
        .dispatch_widget_events(
            "openjson-eq",
            vec![
                A2uiHostWidgetInput::DataPatch {
                    path: "/gain".into(),
                    value: json!(0.85),
                },
                A2uiHostWidgetInput::InvokeCall {
                    call_id: "call-gain-1".into(),
                    function: "agent.apply_gain".into(),
                    args: BTreeMap::from([(
                        "gain".into(),
                        A2uiBoundValue::Path {
                            path: "/gain".into(),
                        },
                    )]),
                    target: A2uiCallTarget::Agent,
                },
            ],
            None,
        )
        .unwrap();

    let events = session.drain_agent_events();
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].function, "agent.apply_gain");
    assert_eq!(events[0].resolved_args.get("gain"), Some(&json!(0.85)));

    let snap = session.export_snapshot("openjson-eq").unwrap();
    assert_eq!(snap.surface_id, "openjson-eq");
    assert_eq!(snap.components.len(), 5);

    let urne_proj = project_a2ui_surfaces_to_urne(session.adapter());
    assert!(
        urne_proj
            .nodes
            .iter()
            .any(|n| n.id == "a2ui.surface:openjson-eq")
    );
    validate_a2ui_urne_projection(&urne_proj).expect("URNE projection valid");
}

#[test]
fn open_json_ui_rejects_unknown_component_oversized_input_and_deep_nesting() {
    let unknown_payload = json!({
        "surface_id": "bad-kind",
        "title": "Bad",
        "placement": { "mode": "docked", "target_node": null },
        "root": { "kind": "script_iframe" }
    })
    .to_string();
    let err = translate_open_json_ui(&unknown_payload).unwrap_err();
    assert!(matches!(
        err,
        A2uiError::UnknownComponent { ref catalog_id, ref component_type }
            if catalog_id == "open_json_ui" && component_type == "script_iframe"
    ));

    let oversized = " ".repeat(MAX_ADAPTER_INPUT_BYTES + 1);
    let err = translate_open_json_ui(&oversized).unwrap_err();
    assert!(matches!(err, A2uiError::LimitExceeded { .. }));

    let mut deep_node = json!({ "kind": "text", "props": { "text": "leaf" } });
    for _ in 0..=(MAX_A2UI_TREE_DEPTH + 1) {
        deep_node = json!({
            "kind": "column",
            "children": [deep_node]
        });
    }
    let deep_payload = json!({
        "surface_id": "too-deep",
        "title": "Deep",
        "placement": { "mode": "docked", "target_node": null },
        "root": deep_node
    })
    .to_string();
    let err = translate_open_json_ui(&deep_payload).unwrap_err();
    assert!(matches!(err, A2uiError::LimitExceeded { .. }));
}

#[test]
fn openui_lang_lowers_dsl_with_data_directives_and_rehosts_in_docking_service() {
    let dsl = r#"
        # OpenUI Lang inspector definition
        @root card
        @data /status = "Ready"
        @data /threshold = 0.75

        // Component declarations
        label = Text(@path("/status"))
        knob = Slider(value = @path("/threshold"), min = 0.0, max = 1.0, label = "Threshold")
        row = Row([label, knob], gap_px = 8)
        summary = MarkdownView("Live DSL metrics")
        card = Card("DSL Telemetry", [row, summary])
    "#;

    let messages = translate_openui_lang(
        dsl,
        "dsl-surface",
        "DSL Telemetry",
        A2uiPlacement::Inline {
            conversation_id: "conv-dsl".into(),
            turn_id: Some("t-1".into()),
            max_height_px: None,
        },
    )
    .expect("valid OpenUI Lang lowers cleanly");
    let jsonl = encode_a2ui_messages_jsonl(&messages).unwrap();

    let mut service = make_service_with_root();
    let mut session = A2uiHostSession::with_builtin_catalog(vec![]).unwrap();
    session
        .apply_jsonl_to_docking(&jsonl, &mut service, CommandId::from("cmd-dsl-apply"), None)
        .unwrap();

    let resolved_label = session
        .adapter()
        .resolve_component_props("dsl-surface", "label")
        .unwrap();
    assert_eq!(resolved_label.get("text"), Some(&json!("Ready")));

    let resolved_knob = session
        .adapter()
        .resolve_component_props("dsl-surface", "knob")
        .unwrap();
    assert_eq!(resolved_knob.get("value"), Some(&json!(0.75)));

    session
        .rehost_surface_in_docking(
            "dsl-surface",
            A2uiPlacement::Docked { target_node: None },
            &mut service,
            CommandId::from("cmd-dsl-dock"),
        )
        .expect("Inline DSL surface promotes to Docked panel");

    let surface = session.adapter().surface("dsl-surface").unwrap();
    assert_eq!(surface.placement.mode(), A2uiSurfaceMode::Docked);
    let snap = service.snapshot();
    assert!(
        snap.document
            .panels
            .iter()
            .any(|p| p.id.0.as_str() == "a2ui.panel.dsl-surface")
    );
}

#[test]
fn openui_lang_rejects_syntax_errors_unknown_components_and_cycles() {
    let placement = A2uiPlacement::Docked { target_node: None };

    let unknown_comp = r#"card = EvilWidget("boom")"#;
    let err = translate_openui_lang(unknown_comp, "s1", "S1", placement.clone()).unwrap_err();
    assert!(matches!(
        err,
        A2uiError::UnknownComponent { ref catalog_id, ref component_type }
            if catalog_id == "openui_lang" && component_type == "EvilWidget"
    ));

    let syntax_err = r#"card = Card("unterminated""#;
    let err = translate_openui_lang(syntax_err, "s2", "S2", placement.clone()).unwrap_err();
    assert!(matches!(err, A2uiError::MalformedStream { .. }));

    let cycle = r#"
        @root a
        a = Column([b])
        b = Row([a])
    "#;
    let err = translate_openui_lang(cycle, "s3", "S3", placement).unwrap_err();
    assert!(matches!(err, A2uiError::InvalidGraph { .. }));
}

#[test]
fn mcp_app_resource_lowers_ui_uri_with_fail_closed_permissions_and_denies_ungranted_tool_calls() {
    let descriptor = json!({
        "uri": "ui://audio-server.local/panels/inspector",
        "surface_id": "mcp-inspector",
        "title": "MCP Audio Inspector",
        "placement": {
            "mode": "inline",
            "conversation_id": "conv-mcp"
        },
        "declared_tools": [
            {
                "tool_name": "read_metrics",
                "permission_id": "mcp.read_metrics",
                "sensitivity": "local_read",
                "justification": "Inspect audio latency counters"
            },
            {
                "tool_name": "wipe_state",
                "permission_id": "mcp.wipe_state",
                "sensitivity": "destructive",
                "justification": "Delete workspace cache"
            }
        ],
        "body": {
            "format": "markdown",
            "markdown": "# Audio Server\nReady for inspection."
        }
    })
    .to_string();

    let bundle = translate_mcp_app_resource(&descriptor).expect("valid MCP App lowers");
    assert_eq!(bundle.uri, "ui://audio-server.local/panels/inspector");
    assert_eq!(bundle.permission_manifest.len(), 2);
    assert_eq!(
        bundle.permission_manifest[0].policy,
        PermissionPolicy::PromptRequired
    );
    assert_eq!(
        bundle.permission_manifest[1].policy,
        PermissionPolicy::Denied
    );

    let jsonl = encode_a2ui_messages_jsonl(&bundle.messages).unwrap();
    let mut service = make_service_with_root();
    let mut session = A2uiHostSession::with_builtin_catalog(bundle.permission_manifest).unwrap();
    session
        .apply_jsonl_to_docking(&jsonl, &mut service, CommandId::from("cmd-mcp-init"), None)
        .unwrap();

    // PromptRequired call is denied fail-closed until explicitly approved by the host user.
    let read_call = A2uiMessage::CallRendererFunction {
        surface_id: "mcp-inspector".into(),
        call_id: "call-read-1".into(),
        function: "dock.float_panel".into(),
        args: BTreeMap::new(),
        required_permission: Some("mcp.read_metrics".into()),
    };
    let denied_before_grant = session
        .adapter_mut()
        .apply_message(read_call.clone(), None)
        .unwrap_err();
    assert!(matches!(
        denied_before_grant,
        A2uiError::PermissionDenied { ref permission_id, .. } if permission_id == "mcp.read_metrics"
    ));

    // Once host grants the PromptRequired permission, the call succeeds.
    session
        .adapter_mut()
        .grant_permission("mcp.read_metrics")
        .expect("PromptRequired permission can be granted explicitly");
    let authorized = session
        .adapter_mut()
        .apply_message(read_call, None)
        .expect("granted PromptRequired call succeeds");
    assert_eq!(authorized.renderer_calls.len(), 1);

    // Destructive tool cannot be granted and always fails closed.
    let grant_destructive = session.adapter_mut().grant_permission("mcp.wipe_state");
    assert!(matches!(
        grant_destructive,
        Err(A2uiError::PermissionDenied { ref permission_id, .. }) if permission_id == "mcp.wipe_state"
    ));
    let destructive_call = A2uiMessage::CallRendererFunction {
        surface_id: "mcp-inspector".into(),
        call_id: "call-wipe-1".into(),
        function: "dock.float_panel".into(),
        args: BTreeMap::new(),
        required_permission: Some("mcp.wipe_state".into()),
    };
    let denied_destructive = session
        .adapter_mut()
        .apply_message(destructive_call, None)
        .unwrap_err();
    assert!(matches!(
        denied_destructive,
        A2uiError::PermissionDenied { ref permission_id, .. } if permission_id == "mcp.wipe_state"
    ));
}

#[test]
fn mcp_app_resource_rejects_non_ui_uri_and_traversal() {
    for bad_uri in [
        "https://evil.example/panel",
        "ui://server",
        "ui://server/../secret/panel",
        "ui://server/a//b",
        "ui://server/white space",
    ] {
        let descriptor = json!({
            "uri": bad_uri,
            "surface_id": "bad-mcp",
            "title": "Bad MCP",
            "placement": { "mode": "docked", "target_node": null },
            "body": { "format": "markdown", "markdown": "hello" }
        })
        .to_string();
        let err = translate_mcp_app_resource(&descriptor).unwrap_err();
        assert!(
            matches!(err, A2uiError::MalformedStream { .. }),
            "expected MalformedStream for '{bad_uri}', got {err:?}"
        );
    }
}
