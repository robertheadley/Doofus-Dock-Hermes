//! Minimal GUI-free reference host application demonstrating DoofusDock's
//! reusable A2UI v1.0 host integration runtime (`A2uiHostSession`):
//!
//! 1. Inline conversational surface creation & reactive `@path` data updates
//! 2. Promotion across Inline -> Docked -> Floating -> Inline -> Docked
//! 3. Persistent surface snapshot export & restore
//! 4. Permission-controlled capability invocation (fail-closed -> granted)
//! 5. Agent-directed event dispatch (`agent.*` -> `drain_agent_events`)
//! 6. URNE v2 projection (`project_a2ui_surfaces_to_urne`) & DebugBridge inspection

use doofusdock_core::ucm::SensitivityClass;
use doofusdock_core::{
    A2uiCallTarget, A2uiError, A2uiHostSession, A2uiHostWidgetInput, A2uiPlacement,
    A2uiSurfaceMode, AuditOptions, AuditStream, CommandId, DebugBridge, DebugBridgeCommand,
    DebugBridgePermission, DebugBridgePrincipal, DebugBridgeRequest, DockingService,
    LayoutDocument, LayoutId, Node, PanelDescriptor, PermissionManifestEntry, PermissionPolicy,
    WorkspaceId, project_a2ui_surfaces_to_urne, validate_a2ui_urne_projection,
};
use serde_json::json;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // 1. Initialize workspace document & host A2UI session with permission manifest.
    let mut doc = LayoutDocument::new(
        LayoutId::from("a2ui-host-ref-layout"),
        WorkspaceId::from("ws-ref"),
    );
    let mut base = PanelDescriptor::new("host.chat", "Agent Chat");
    base.close_policy = doofusdock_core::ClosePolicy::Forbidden;
    doc.panels = Arc::new(vec![base]);
    doc.root = Some(Node::tabs(
        "tabs-root",
        vec![Node::panel("leaf-chat", "host.chat")],
        0,
    ));
    let mut service = DockingService::new(doc, 64)?;

    let mut session = A2uiHostSession::with_builtin_catalog(vec![PermissionManifestEntry {
        permission_id: "audio.input.capture".into(),
        sensitivity: SensitivityClass::HardwareCapture,
        policy: PermissionPolicy::PromptRequired,
        justification: "Hardware audio capture requires user consent.".into(),
    }])?;

    // 2. Create an inline conversational A2UI surface (emits zero docking mutations).
    let stream = [
        json!({
            "type": "createSurface",
            "version": "1.0",
            "surface_id": "agent_tool_card",
            "title": "Build Diagnostics",
            "catalog_ids": ["basic_catalog", "doofusdock_catalog"],
            "placement": {
                "mode": "inline",
                "conversation_id": "conv-42",
                "turn_id": "turn-1",
                "max_height_px": 260.0
            }
        })
        .to_string(),
        json!({
            "type": "updateComponents",
            "surface_id": "agent_tool_card",
            "root_id": "root",
            "components": [
                {
                    "id": "root",
                    "catalog_id": "basic_catalog",
                    "component_type": "Column",
                    "children": ["summary", "approve_btn"]
                },
                {
                    "id": "summary",
                    "catalog_id": "basic_catalog",
                    "component_type": "Text",
                    "props": { "text": { "@path": "/status" }, "variant": "title" }
                },
                {
                    "id": "approve_btn",
                    "catalog_id": "basic_catalog",
                    "component_type": "Button",
                    "props": {
                        "label": "Approve Build",
                        "accessible_label": "Approve production artifact build",
                        "action": {
                            "@call": "agent.approve_build",
                            "args": { "target": "win64", "note": { "@path": "/status" } }
                        }
                    }
                }
            ]
        })
        .to_string(),
        json!({
            "type": "updateDataModel",
            "surface_id": "agent_tool_card",
            "ops": [{ "op": "set", "path": "/status", "value": "Ready to promote" }]
        })
        .to_string(),
    ]
    .join("\n");

    let initial = session.apply_jsonl_to_docking(
        &stream,
        &mut service,
        CommandId::from("a2ui-inline-create"),
        None,
    )?;
    assert!(initial.operations.is_empty());
    assert_eq!(
        session
            .adapter()
            .inline_surfaces_for_conversation("conv-42")
            .len(),
        1
    );

    // 3. Dispatch agent-directed event & verify bounded queue drain.
    session.dispatch_widget_events(
        "agent_tool_card",
        vec![A2uiHostWidgetInput::InvokeCall {
            call_id: "c-agent-1".into(),
            function: "agent.approve_build".into(),
            args: BTreeMap::new(),
            target: A2uiCallTarget::Auto,
        }],
        None,
    )?;
    let queued = session.drain_agent_events();
    assert_eq!(queued.len(), 1);
    assert_eq!(queued[0].function, "agent.approve_build");

    // 4. Fail-closed permission enforcement -> grant -> invoke sensitive capability.
    let denied = session.dispatch_widget_events(
        "agent_tool_card",
        vec![A2uiHostWidgetInput::InvokeCall {
            call_id: "c-mic-1".into(),
            function: "audio.input.capture".into(),
            args: BTreeMap::new(),
            target: A2uiCallTarget::Renderer,
        }],
        None,
    );
    assert!(matches!(denied, Err(A2uiError::PermissionDenied { .. })));
    session
        .adapter_mut()
        .grant_permission("audio.input.capture")?;
    let granted = session.dispatch_widget_events(
        "agent_tool_card",
        vec![A2uiHostWidgetInput::InvokeCall {
            call_id: "c-mic-2".into(),
            function: "audio.input.capture".into(),
            args: BTreeMap::new(),
            target: A2uiCallTarget::Renderer,
        }],
        None,
    )?;
    assert_eq!(granted.renderer_calls.len(), 1);

    // 5. Rehost seamlessly: Inline -> Docked -> Floating -> Inline -> Docked.
    session.rehost_surface_in_docking(
        "agent_tool_card",
        A2uiPlacement::Docked { target_node: None },
        &mut service,
        CommandId::from("rehost-docked-1"),
    )?;
    assert_eq!(
        session
            .adapter()
            .surface("agent_tool_card")
            .unwrap()
            .placement
            .mode(),
        A2uiSurfaceMode::Docked
    );
    session.rehost_surface_in_docking(
        "agent_tool_card",
        A2uiPlacement::Floating {
            x: 80.0,
            y: 80.0,
            width: 420.0,
            height: 300.0,
            monitor: None,
        },
        &mut service,
        CommandId::from("rehost-floating"),
    )?;
    assert_eq!(service.snapshot().document.floating_windows.len(), 1);
    session.rehost_surface_in_docking(
        "agent_tool_card",
        A2uiPlacement::Inline {
            conversation_id: "conv-42".into(),
            turn_id: Some("turn-1".into()),
            max_height_px: Some(260.0),
        },
        &mut service,
        CommandId::from("rehost-inline"),
    )?;
    assert_eq!(service.snapshot().document.floating_windows.len(), 0);
    session.rehost_surface_in_docking(
        "agent_tool_card",
        A2uiPlacement::Docked { target_node: None },
        &mut service,
        CommandId::from("rehost-docked-2"),
    )?;

    // 6. Export snapshot, inspect via URNE v2 and DebugBridge, then restore in a fresh session.
    let snapshot = session.export_snapshot("agent_tool_card")?;
    let urne = project_a2ui_surfaces_to_urne(session.adapter());
    validate_a2ui_urne_projection(&urne)?;

    let mut audit = AuditStream::new(PathBuf::new(), AuditOptions::default());
    let principal =
        DebugBridgePrincipal::new("ref-inspector", [DebugBridgePermission::InspectLayout])?;
    let req_bytes = serde_json::to_vec(&DebugBridgeRequest {
        protocol_version: doofusdock_core::DEBUG_BRIDGE_PROTOCOL_VERSION,
        request_id: "req-a2ui-1".into(),
        command: DebugBridgeCommand::InspectA2uiSurfaces,
    })?;
    let resp_bytes = DebugBridge::new(&mut service, &mut audit)
        .with_a2ui(session.adapter())
        .dispatch_json(&req_bytes, &principal)?;
    let resp: doofusdock_core::DebugBridgeResponse = serde_json::from_slice(&resp_bytes)?;
    assert!(resp.result.is_ok());

    let mut restored_session = A2uiHostSession::with_builtin_catalog(vec![])?;
    let mut fresh_service = DockingService::new(
        LayoutDocument::new(LayoutId::from("restored"), WorkspaceId::from("ws-ref")),
        32,
    )?;
    restored_session.restore_persistent_surface(
        snapshot,
        A2uiPlacement::Docked { target_node: None },
        &mut fresh_service,
        CommandId::from("restore-1"),
    )?;

    println!(
        "a2ui_host_consumer ok: urne_nodes={}, dock_panels={}, restored_surfaces={}",
        urne.nodes.len(),
        fresh_service.snapshot().document.panels.len(),
        restored_session.adapter().surfaces().len()
    );
    Ok(())
}
