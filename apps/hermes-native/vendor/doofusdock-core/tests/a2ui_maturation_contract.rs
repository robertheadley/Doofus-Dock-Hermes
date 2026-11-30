use doofus_ucm::SensitivityClass;
use doofusdock_core::{
    A2uiCallTarget, A2uiError, A2uiHostSession, A2uiHostWidgetInput, A2uiIncrementalStreamParser,
    A2uiMessage, A2uiSurfaceAdapter, CommandId, DockingService, LayoutDocument, LayoutId,
    MAX_A2UI_LINE_BYTES, Node, PanelDescriptor, PermissionManifestEntry, PermissionPolicy,
    WorkspaceId, evaluate_local_formula, export_doofusdock_a2ui_catalog,
    reference_agent_chat_transcript_jsonl, reference_audio_spectrum_deck_jsonl,
    reference_interactive_form_jsonl, reference_telemetry_dashboard_jsonl,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

fn sample_service() -> DockingService {
    let mut doc = LayoutDocument::new(LayoutId::from("a2ui-maturation"), WorkspaceId::from("main"));
    doc.panels = Arc::new(vec![PanelDescriptor::new("host.main", "Main")]);
    doc.root = Some(Node::tabs(
        "tabs-main",
        vec![Node::panel("leaf-main", "host.main")],
        0,
    ));
    DockingService::new(doc, 32).expect("valid layout")
}

#[test]
fn incremental_stream_parser_handles_arbitrary_chunks_and_enforces_limits() {
    let jsonl = reference_telemetry_dashboard_jsonl("telemetry_chunked").unwrap();
    let mut parser = A2uiIncrementalStreamParser::new();
    let mut streamed_msgs = Vec::new();

    // Stream with CRLF and tiny odd-byte chunks splitting UTF-8 lines mid-token.
    let crlf = jsonl.replace('\n', "\r\n");
    for chunk in crlf.as_bytes().chunks(7) {
        let s = std::str::from_utf8(chunk).expect("ascii jsonl");
        streamed_msgs.extend(parser.push_chunk(s).unwrap());
    }
    streamed_msgs.extend(parser.finish().unwrap());

    assert_eq!(streamed_msgs.len(), 3);
    assert_eq!(parser.messages_parsed(), 3);
    assert_eq!(parser.buffered_bytes(), 0);

    // Oversized partial line fails immediately before newline allocation growth.
    let mut oversized_parser = A2uiIncrementalStreamParser::new();
    let big = "x".repeat(MAX_A2UI_LINE_BYTES + 1);
    let err = oversized_parser.push_chunk(&big).unwrap_err();
    assert!(matches!(
        err,
        A2uiError::LimitExceeded {
            ref limit_name,
            ..
        } if limit_name == "MAX_A2UI_LINE_BYTES"
    ));
}

#[test]
fn local_formula_evaluator_computes_deterministic_results_and_fails_closed() {
    let data = json!({
        "metrics": { "fps": 119.654, "samples": [10, 20, 30] },
        "user": { "name": "Ada", "tier": null },
        "limit": { "enabled": true }
    });

    assert_eq!(
        evaluate_local_formula(
            "concat(@/user/name, ': ', format_number(clamp(@/metrics/fps, 0, 120), 1), ' fps')",
            &data
        )
        .unwrap(),
        Value::String("Ada: 119.7 fps".into())
    );
    assert_eq!(
        evaluate_local_formula("add(mul(2, 5), div(9, 3), sub(4, 1))", &data).unwrap(),
        json!(16)
    );
    assert_eq!(
        evaluate_local_formula(
            "if(gte(len(@/metrics/samples), 3), coalesce(@/user/tier, 'pro'), 'basic')",
            &data
        )
        .unwrap(),
        json!("pro")
    );
    assert_eq!(
        evaluate_local_formula(
            "if(eq(@/limit/enabled, true), ne(@/user/name, 'Bob'), false)",
            &data
        )
        .unwrap(),
        json!(true)
    );
    assert_eq!(
        evaluate_local_formula("lt(1, 2)", &data).unwrap(),
        json!(true)
    );
    assert_eq!(
        evaluate_local_formula("gt(5, 3)", &data).unwrap(),
        json!(true)
    );
    assert_eq!(
        evaluate_local_formula("lte(3, 3)", &data).unwrap(),
        json!(true)
    );

    assert!(matches!(
        evaluate_local_formula("unknown_fn(1)", &data).unwrap_err(),
        A2uiError::UnknownFunction { .. }
    ));
    assert!(matches!(
        evaluate_local_formula("div(10, 0)", &data).unwrap_err(),
        A2uiError::MalformedStream { .. }
    ));
}

#[test]
fn all_four_reference_surfaces_stream_validate_snapshot_and_enforce_permissions() {
    let catalog = export_doofusdock_a2ui_catalog().unwrap();
    let streams = [
        (
            "telemetry_ref",
            reference_telemetry_dashboard_jsonl("telemetry_ref").unwrap(),
        ),
        (
            "form_ref",
            reference_interactive_form_jsonl("form_ref").unwrap(),
        ),
        (
            "audio_ref",
            reference_audio_spectrum_deck_jsonl("audio_ref").unwrap(),
        ),
        (
            "chat_ref",
            reference_agent_chat_transcript_jsonl("chat_ref", "conv-ref").unwrap(),
        ),
    ];

    let perms = vec![PermissionManifestEntry {
        permission_id: "audio.input.capture".into(),
        sensitivity: SensitivityClass::HardwareCapture,
        policy: PermissionPolicy::PromptRequired,
        justification: "Live audio hardware capture requires approval.".into(),
    }];

    let mut service = sample_service();
    let mut session = A2uiHostSession::with_builtin_catalog(perms.clone()).unwrap();

    for (surface_id, jsonl) in &streams {
        let mut parser = A2uiIncrementalStreamParser::new();
        let mut msgs = parser.push_chunk(jsonl).unwrap();
        msgs.extend(parser.finish().unwrap());
        assert_eq!(
            msgs.len(),
            3,
            "{surface_id} should have 3 JSONL envelope msgs"
        );

        // Validate every reference surface both via standalone adapter & live docking host.
        let mut adapter = A2uiSurfaceAdapter::new(catalog.clone(), perms.clone()).unwrap();
        for msg in msgs {
            adapter.apply_message(msg, None).unwrap();
        }
        let snapshot = adapter.export_surface_snapshot(surface_id).unwrap();
        snapshot.validate(&catalog).unwrap();

        session
            .apply_jsonl_to_docking(jsonl, &mut service, CommandId::from(*surface_id), None)
            .unwrap();
    }

    // Inline surface does not allocate a docking panel; docked + floating + deck surfaces do.
    let inline_surface = session.adapter().surfaces().get("chat_ref").unwrap();
    assert_eq!(
        inline_surface.placement.mode(),
        doofusdock_core::A2uiSurfaceMode::Inline
    );

    // Permission-gated capture call fails closed before grant, then succeeds after grant.
    let err = session
        .adapter_mut()
        .apply_message(
            A2uiMessage::CallRendererFunction {
                surface_id: "audio_ref".into(),
                call_id: "cap-1".into(),
                function: "audio.analysis.windowed_fft".into(),
                args: BTreeMap::new(),
                required_permission: Some("audio.input.capture".into()),
            },
            None,
        )
        .unwrap_err();
    assert!(matches!(err, A2uiError::PermissionDenied { .. }));
    session
        .adapter_mut()
        .grant_permission("audio.input.capture")
        .unwrap();
    let granted = session
        .adapter_mut()
        .apply_message(
            A2uiMessage::CallRendererFunction {
                surface_id: "audio_ref".into(),
                call_id: "cap-2".into(),
                function: "audio.analysis.windowed_fft".into(),
                args: BTreeMap::new(),
                required_permission: Some("audio.input.capture".into()),
            },
            None,
        )
        .unwrap();
    assert_eq!(granted.renderer_calls.len(), 1);

    // Agent callback button queues structured A2uiAgentEvent without layout mutation.
    session
        .dispatch_widget_events(
            "chat_ref",
            vec![A2uiHostWidgetInput::InvokeCall {
                call_id: "agent-1".into(),
                function: "agent.request_check".into(),
                args: BTreeMap::new(),
                target: A2uiCallTarget::Auto,
            }],
            None,
        )
        .unwrap();
    assert_eq!(session.drain_agent_events().len(), 1);
}
