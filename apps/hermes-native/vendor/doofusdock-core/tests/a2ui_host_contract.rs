use doofusdock_core::ucm::SensitivityClass;
use doofusdock_core::{
    A2uiCallTarget, A2uiError, A2uiHostSession, A2uiHostWidgetInput, A2uiPlacement,
    A2uiSurfaceMode, AuditOptions, AuditStream, CommandId, DebugBridge, DebugBridgeCommand,
    DebugBridgePayload, DebugBridgePermission, DebugBridgePrincipal, DebugBridgeRequest,
    DebugBridgeResponse, DockingService, LayoutDocument, LayoutId, MAX_PENDING_AGENT_EVENTS, Node,
    PanelDescriptor, PermissionManifestEntry, PermissionPolicy, WorkspaceId,
    project_a2ui_surfaces_to_urne, validate_a2ui_urne_projection,
};
use serde_json::json;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

fn make_service_with_root() -> DockingService {
    let mut doc = LayoutDocument::new(
        LayoutId::from("a2ui-host-contract"),
        WorkspaceId::from("ws-host"),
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

fn sample_inline_stream(surface_id: &str, conv_id: &str) -> String {
    [
        json!({
            "type": "createSurface",
            "version": "1.0",
            "surface_id": surface_id,
            "title": "Inline Deployment Review",
            "catalog_ids": ["basic_catalog", "doofusdock_catalog"],
            "placement": {
                "mode": "inline",
                "conversation_id": conv_id,
                "turn_id": "turn-1",
                "max_height_px": 280.0
            }
        })
        .to_string(),
        json!({
            "type": "updateComponents",
            "surface_id": surface_id,
            "root_id": "root",
            "components": [
                {
                    "id": "root",
                    "catalog_id": "basic_catalog",
                    "component_type": "Column",
                    "children": ["msg", "approve"]
                },
                {
                    "id": "msg",
                    "catalog_id": "basic_catalog",
                    "component_type": "Text",
                    "props": { "text": { "@path": "/status" }, "variant": "title" }
                },
                {
                    "id": "approve",
                    "catalog_id": "basic_catalog",
                    "component_type": "Button",
                    "props": {
                        "label": "Approve",
                        "accessible_label": "Approve deploy action",
                        "action": {
                            "@call": "agent.confirm_deploy",
                            "args": { "env": "staging", "status": { "@path": "/status" } }
                        }
                    }
                }
            ]
        })
        .to_string(),
        json!({
            "type": "updateDataModel",
            "surface_id": surface_id,
            "ops": [{ "op": "set", "path": "/status", "value": "Awaiting review" }]
        })
        .to_string(),
    ]
    .join("\n")
}

#[test]
fn inline_surface_emits_zero_docking_ops_and_rehosts_across_all_modes() {
    let mut service = make_service_with_root();
    let mut session = A2uiHostSession::with_builtin_catalog(vec![]).unwrap();
    let initial_rev = service.snapshot().revision;

    let stream = sample_inline_stream("inline_card", "conv-9");
    let create_outcome = session
        .apply_jsonl_to_docking(&stream, &mut service, CommandId::from("inline-1"), None)
        .unwrap();
    assert!(create_outcome.operations.is_empty());
    assert_eq!(service.snapshot().revision, initial_rev);
    assert_eq!(
        session
            .adapter()
            .inline_surfaces_for_conversation("conv-9")
            .len(),
        1
    );

    // Inline -> Docked -> Floating -> Inline -> Docked round-trip via shared host session.
    session
        .rehost_surface_in_docking(
            "inline_card",
            A2uiPlacement::Docked { target_node: None },
            &mut service,
            CommandId::from("rehost-1"),
        )
        .unwrap();
    assert_eq!(
        session
            .adapter()
            .surface("inline_card")
            .unwrap()
            .placement
            .mode(),
        A2uiSurfaceMode::Docked
    );
    assert!(
        session
            .adapter()
            .surface_for_panel(&doofusdock_core::PanelId::from("a2ui.panel.inline_card"))
            .is_some()
    );
    assert_eq!(service.snapshot().document.panels.len(), 2);

    session
        .rehost_surface_in_docking(
            "inline_card",
            A2uiPlacement::Floating {
                x: 40.0,
                y: 40.0,
                width: 360.0,
                height: 280.0,
                monitor: None,
            },
            &mut service,
            CommandId::from("rehost-2"),
        )
        .unwrap();
    assert_eq!(service.snapshot().document.floating_windows.len(), 1);
    assert_eq!(
        session
            .adapter()
            .surface("inline_card")
            .unwrap()
            .placement
            .mode(),
        A2uiSurfaceMode::Floating
    );

    session
        .rehost_surface_in_docking(
            "inline_card",
            A2uiPlacement::Inline {
                conversation_id: "conv-9".into(),
                turn_id: Some("turn-2".into()),
                max_height_px: Some(240.0),
            },
            &mut service,
            CommandId::from("rehost-3"),
        )
        .unwrap();
    assert_eq!(service.snapshot().document.floating_windows.len(), 0);

    // Re-promoting back from Inline reopens the closed panel cleanly into DockingService.
    session
        .rehost_surface_in_docking(
            "inline_card",
            A2uiPlacement::Docked { target_node: None },
            &mut service,
            CommandId::from("rehost-4"),
        )
        .unwrap();
    assert_eq!(
        session
            .adapter()
            .surface("inline_card")
            .unwrap()
            .placement
            .mode(),
        A2uiSurfaceMode::Docked
    );
}

#[test]
fn persistent_snapshot_restores_permissions_fail_closed_and_agent_queue_is_bounded() {
    let mut service = make_service_with_root();
    let mut session = A2uiHostSession::with_builtin_catalog(vec![PermissionManifestEntry {
        permission_id: "audio.input.capture".into(),
        sensitivity: SensitivityClass::HardwareCapture,
        policy: PermissionPolicy::PromptRequired,
        justification: "Hardware capture requires user grant.".into(),
    }])
    .unwrap();

    let stream = sample_inline_stream("persist_card", "conv-persist");
    session
        .apply_jsonl_to_docking(&stream, &mut service, CommandId::from("c1"), None)
        .unwrap();

    // Agent callback dispatch resolves @path args & bounds queue at MAX_PENDING_AGENT_EVENTS.
    for idx in 0..(MAX_PENDING_AGENT_EVENTS + 5) {
        session
            .dispatch_widget_events(
                "persist_card",
                vec![A2uiHostWidgetInput::InvokeCall {
                    call_id: format!("call-{idx}"),
                    function: "agent.confirm_deploy".into(),
                    args: BTreeMap::from([(
                        "status".into(),
                        doofusdock_core::A2uiBoundValue::Path {
                            path: "/status".into(),
                        },
                    )]),
                    target: A2uiCallTarget::Auto,
                }],
                None,
            )
            .unwrap();
    }
    assert_eq!(
        session.pending_agent_event_count(),
        MAX_PENDING_AGENT_EVENTS
    );
    assert_eq!(session.dropped_agent_event_count(), 5);
    let drained = session.drain_agent_events();
    assert_eq!(drained.len(), MAX_PENDING_AGENT_EVENTS);
    assert_eq!(drained[0].call_id, "call-5");
    assert_eq!(drained[0].resolved_args["status"], json!("Awaiting review"));

    // Snapshot persistence round-trip preserves permission manifest fail-closed guarantees.
    let snapshot = session.export_snapshot("persist_card").unwrap();
    let mut restored_session = A2uiHostSession::with_builtin_catalog(vec![]).unwrap();
    let mut restored_service = make_service_with_root();
    restored_session
        .restore_persistent_surface(
            snapshot,
            A2uiPlacement::Floating {
                x: 20.0,
                y: 20.0,
                width: 320.0,
                height: 240.0,
                monitor: None,
            },
            &mut restored_service,
            CommandId::from("restore"),
        )
        .unwrap();
    assert_eq!(
        restored_service.snapshot().document.floating_windows.len(),
        1
    );

    let denied = restored_session.dispatch_widget_events(
        "persist_card",
        vec![A2uiHostWidgetInput::InvokeCall {
            call_id: "mic-check".into(),
            function: "audio.input.capture".into(),
            args: BTreeMap::new(),
            target: A2uiCallTarget::Renderer,
        }],
        None,
    );
    assert!(matches!(denied, Err(A2uiError::PermissionDenied { .. })));

    restored_session
        .adapter_mut()
        .grant_permission("audio.input.capture")
        .unwrap();
    let granted = restored_session
        .dispatch_widget_events(
            "persist_card",
            vec![A2uiHostWidgetInput::InvokeCall {
                call_id: "mic-ok".into(),
                function: "audio.input.capture".into(),
                args: BTreeMap::new(),
                target: A2uiCallTarget::Renderer,
            }],
            None,
        )
        .unwrap();
    assert_eq!(granted.renderer_calls.len(), 1);
}

#[test]
fn urne_projection_and_debug_bridge_inspect_active_a2ui_surfaces_fail_closed() {
    let mut service = make_service_with_root();
    let mut session = A2uiHostSession::with_builtin_catalog(vec![]).unwrap();
    let stream = sample_inline_stream("inspect_card", "conv-dbg");
    session
        .apply_jsonl_to_docking(&stream, &mut service, CommandId::from("dbg-1"), None)
        .unwrap();

    // 1. URNE v2 projection has zero dangling edges & carries inline metadata.
    let urne = project_a2ui_surfaces_to_urne(session.adapter());
    validate_a2ui_urne_projection(&urne).unwrap();
    assert_eq!(urne.nodes.len(), 2);
    assert_eq!(urne.edges.len(), 2);
    let surf_node = urne
        .nodes
        .iter()
        .find(|n| n.node_type == "a2ui_surface")
        .unwrap();
    assert_eq!(surf_node.metadata["mode"], json!("inline"));
    assert_eq!(surf_node.metadata["conversation_id"], json!("conv-dbg"));

    // 2. DebugBridge fails closed when InspectA2uiSurfaces is called without attached adapter.
    let mut audit = AuditStream::new(PathBuf::new(), AuditOptions::default());
    let principal =
        DebugBridgePrincipal::new("inspector", [DebugBridgePermission::InspectLayout]).unwrap();
    let req_bytes = serde_json::to_vec(&DebugBridgeRequest {
        protocol_version: doofusdock_core::DEBUG_BRIDGE_PROTOCOL_VERSION,
        request_id: "req-1".into(),
        command: DebugBridgeCommand::InspectA2uiSurfaces,
    })
    .unwrap();

    let detached_resp: DebugBridgeResponse = serde_json::from_slice(
        &DebugBridge::new(&mut service, &mut audit)
            .dispatch_json(&req_bytes, &principal)
            .unwrap(),
    )
    .unwrap();
    assert!(detached_resp.result.is_err());

    // 3. Attached DebugBridge returns valid A2UI summary; unprivileged principal is denied.
    let attached_resp: DebugBridgeResponse = serde_json::from_slice(
        &DebugBridge::new(&mut service, &mut audit)
            .with_a2ui(session.adapter())
            .dispatch_json(&req_bytes, &principal)
            .unwrap(),
    )
    .unwrap();
    match attached_resp.result.unwrap() {
        DebugBridgePayload::A2uiSurfaces(snap) => {
            assert_eq!(snap.surfaces.len(), 1);
            assert_eq!(snap.surfaces[0].surface_id, "inspect_card");
            assert_eq!(snap.surfaces[0].mode, A2uiSurfaceMode::Inline);
        }
        other => panic!("Unexpected DebugBridge payload: {other:?}"),
    }

    let unpriv = DebugBridgePrincipal::new("no-perm", []).unwrap();
    let denied_resp: DebugBridgeResponse = serde_json::from_slice(
        &DebugBridge::new(&mut service, &mut audit)
            .with_a2ui(session.adapter())
            .dispatch_json(&req_bytes, &unpriv)
            .unwrap(),
    )
    .unwrap();
    assert!(denied_resp.result.is_err());
}
