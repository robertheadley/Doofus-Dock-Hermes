//! Deterministic UCM-validated reference A2UI v1.0 surfaces covering core
//! DoofusDock application patterns (telemetry dashboard, interactive form,
//! permission-gated audio spectrum deck, and inline conversational transcript).

use crate::a2ui::adapters::encode_a2ui_messages_jsonl;
use crate::a2ui::protocol::{
    A2uiBoundValue, A2uiComponentNode, A2uiDataPatchOp, A2uiError, A2uiMessage, A2uiPlacement,
};
use doofus_ucm::{A2UI_BASIC_CATALOG_ID, A2UI_DOOFUSDOCK_CATALOG_ID, A2UI_PROTOCOL_VERSION};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn path_prop(pointer: &str) -> A2uiBoundValue {
    A2uiBoundValue::Path {
        path: pointer.to_owned(),
    }
}

fn lit_str(s: &str) -> A2uiBoundValue {
    A2uiBoundValue::Literal(Value::String(s.to_owned()))
}

fn lit_num(n: f64) -> A2uiBoundValue {
    A2uiBoundValue::Literal(json!(n))
}

fn call_prop(function: &str, args: BTreeMap<String, A2uiBoundValue>) -> A2uiBoundValue {
    A2uiBoundValue::Call {
        function: function.to_owned(),
        args,
    }
}

fn node(
    id: &str,
    catalog_id: &str,
    component_type: &str,
    props: impl IntoIterator<Item = (&'static str, A2uiBoundValue)>,
    children: impl IntoIterator<Item = &'static str>,
) -> A2uiComponentNode {
    A2uiComponentNode {
        id: id.to_owned(),
        catalog_id: catalog_id.to_owned(),
        component_type: component_type.to_owned(),
        props: props.into_iter().map(|(k, v)| (k.to_owned(), v)).collect(),
        children: children.into_iter().map(str::to_owned).collect(),
    }
}

/// Build a docked multi-metric KPI dashboard surface using `TelemetryCard` components.
pub fn reference_telemetry_dashboard_jsonl(surface_id: &str) -> Result<String, A2uiError> {
    let messages = vec![
        A2uiMessage::CreateSurface {
            version: A2UI_PROTOCOL_VERSION.into(),
            surface_id: surface_id.into(),
            title: "Runtime Telemetry Dashboard".into(),
            catalog_ids: vec![
                A2UI_BASIC_CATALOG_ID.into(),
                A2UI_DOOFUSDOCK_CATALOG_ID.into(),
            ],
            placement: A2uiPlacement::Docked { target_node: None },
            role: Some("dashboard".into()),
        },
        A2uiMessage::UpdateComponents {
            surface_id: surface_id.into(),
            root_id: "root".into(),
            components: vec![
                node(
                    "root",
                    A2UI_BASIC_CATALOG_ID,
                    "Column",
                    [("gap_px", lit_num(8.0))],
                    ["header", "cards_row"],
                ),
                node(
                    "header",
                    A2UI_BASIC_CATALOG_ID,
                    "Text",
                    [
                        ("text", lit_str("Framework Runtime Telemetry")),
                        ("variant", lit_str("title")),
                    ],
                    [],
                ),
                node(
                    "cards_row",
                    A2UI_BASIC_CATALOG_ID,
                    "Row",
                    [("gap_px", lit_num(8.0))],
                    ["frame_card", "alloc_card"],
                ),
                node(
                    "frame_card",
                    A2UI_DOOFUSDOCK_CATALOG_ID,
                    "TelemetryCard",
                    [
                        ("title", path_prop("/metrics/frame/title")),
                        ("value", path_prop("/metrics/frame/value")),
                        ("unit", path_prop("/metrics/frame/unit")),
                    ],
                    [],
                ),
                node(
                    "alloc_card",
                    A2UI_DOOFUSDOCK_CATALOG_ID,
                    "TelemetryCard",
                    [
                        ("title", path_prop("/metrics/allocs/title")),
                        ("value", path_prop("/metrics/allocs/value")),
                        ("unit", path_prop("/metrics/allocs/unit")),
                    ],
                    [],
                ),
            ],
        },
        A2uiMessage::UpdateDataModel {
            surface_id: surface_id.into(),
            ops: vec![
                A2uiDataPatchOp::Set {
                    path: "/metrics/frame".into(),
                    value: json!({
                        "title": "UI Frame P95",
                        "value": "0.47",
                        "unit": "ms"
                    }),
                },
                A2uiDataPatchOp::Set {
                    path: "/metrics/allocs".into(),
                    value: json!({
                        "title": "Per-Frame Allocs",
                        "value": "1626",
                        "unit": "reqs"
                    }),
                },
            ],
        },
    ];
    encode_a2ui_messages_jsonl(&messages)
}

/// Build a floating validated `StructuredForm` surface with `@path` fields and `@call` submit.
pub fn reference_interactive_form_jsonl(surface_id: &str) -> Result<String, A2uiError> {
    let mut submit_args = BTreeMap::new();
    submit_args.insert("profile_name".into(), path_prop("/form/name"));
    submit_args.insert("target_fps".into(), path_prop("/form/target_fps"));
    submit_args.insert("reduced_motion".into(), path_prop("/form/reduced_motion"));

    let messages = vec![
        A2uiMessage::CreateSurface {
            version: A2UI_PROTOCOL_VERSION.into(),
            surface_id: surface_id.into(),
            title: "Workspace Profile Editor".into(),
            catalog_ids: vec![
                A2UI_BASIC_CATALOG_ID.into(),
                A2UI_DOOFUSDOCK_CATALOG_ID.into(),
            ],
            placement: A2uiPlacement::Floating {
                x: 120.0,
                y: 90.0,
                width: 420.0,
                height: 300.0,
                monitor: None,
            },
            role: Some("form".into()),
        },
        A2uiMessage::UpdateComponents {
            surface_id: surface_id.into(),
            root_id: "form_root".into(),
            components: vec![
                node(
                    "form_root",
                    A2UI_DOOFUSDOCK_CATALOG_ID,
                    "StructuredForm",
                    [
                        ("title", lit_str("Workspace Runtime Settings")),
                        (
                            "on_submit",
                            call_prop("agent.save_profile", submit_args.clone()),
                        ),
                    ],
                    ["name_input", "fps_slider", "motion_toggle", "submit_btn"],
                ),
                node(
                    "name_input",
                    A2UI_BASIC_CATALOG_ID,
                    "TextField",
                    [
                        ("value", path_prop("/form/name")),
                        ("placeholder", lit_str("Enter profile name")),
                    ],
                    [],
                ),
                node(
                    "fps_slider",
                    A2UI_BASIC_CATALOG_ID,
                    "Slider",
                    [
                        ("value", path_prop("/form/target_fps")),
                        ("min", lit_num(30.0)),
                        ("max", lit_num(240.0)),
                        ("label", lit_str("Target Frame Rate")),
                    ],
                    [],
                ),
                node(
                    "motion_toggle",
                    A2UI_BASIC_CATALOG_ID,
                    "CheckBox",
                    [
                        ("checked", path_prop("/form/reduced_motion")),
                        ("label", lit_str("Prefer Reduced Motion")),
                    ],
                    [],
                ),
                node(
                    "submit_btn",
                    A2UI_BASIC_CATALOG_ID,
                    "Button",
                    [
                        ("label", lit_str("Save Profile")),
                        (
                            "accessible_label",
                            lit_str("Save workspace runtime settings"),
                        ),
                        ("action", call_prop("agent.save_profile", submit_args)),
                    ],
                    [],
                ),
            ],
        },
        A2uiMessage::UpdateDataModel {
            surface_id: surface_id.into(),
            ops: vec![A2uiDataPatchOp::Set {
                path: "/form".into(),
                value: json!({
                    "name": "studio-default",
                    "target_fps": 120.0,
                    "reduced_motion": false
                }),
            }],
        },
    ];
    encode_a2ui_messages_jsonl(&messages)
}

/// Build a docked high-frequency audio spectrum deck with playlist selection and
/// permission-gated capture start action (`audio.input.capture`).
pub fn reference_audio_spectrum_deck_jsonl(surface_id: &str) -> Result<String, A2uiError> {
    let mut capture_args = BTreeMap::new();
    capture_args.insert("stream_id".into(), lit_str("audio.fft.main"));

    let messages = vec![
        A2uiMessage::CreateSurface {
            version: A2UI_PROTOCOL_VERSION.into(),
            surface_id: surface_id.into(),
            title: "Audio Analysis Deck".into(),
            catalog_ids: vec![
                A2UI_BASIC_CATALOG_ID.into(),
                A2UI_DOOFUSDOCK_CATALOG_ID.into(),
            ],
            placement: A2uiPlacement::Docked { target_node: None },
            role: Some("visualization".into()),
        },
        A2uiMessage::UpdateComponents {
            surface_id: surface_id.into(),
            root_id: "deck_root".into(),
            components: vec![
                node(
                    "deck_root",
                    A2UI_BASIC_CATALOG_ID,
                    "Column",
                    [("gap_px", lit_num(6.0))],
                    ["spectrum", "playlist", "capture_btn"],
                ),
                node(
                    "spectrum",
                    A2UI_DOOFUSDOCK_CATALOG_ID,
                    "SpectrumDisplay",
                    [
                        ("stream_id", lit_str("audio.fft.main")),
                        ("db_min", lit_num(-90.0)),
                        ("db_max", lit_num(0.0)),
                    ],
                    [],
                ),
                node(
                    "playlist",
                    A2UI_DOOFUSDOCK_CATALOG_ID,
                    "PlaylistView",
                    [
                        ("items", path_prop("/playlist/tracks")),
                        ("active_index", path_prop("/playlist/active")),
                    ],
                    [],
                ),
                node(
                    "capture_btn",
                    A2UI_BASIC_CATALOG_ID,
                    "Button",
                    [
                        ("label", lit_str("Arm Input Analyzer")),
                        (
                            "accessible_label",
                            lit_str("Arm live hardware audio analyzer"),
                        ),
                        (
                            "action",
                            call_prop("audio.analysis.windowed_fft", capture_args),
                        ),
                    ],
                    [],
                ),
            ],
        },
        A2uiMessage::UpdateDataModel {
            surface_id: surface_id.into(),
            ops: vec![A2uiDataPatchOp::Set {
                path: "/playlist".into(),
                value: json!({
                    "active": 0,
                    "tracks": [
                        { "title": "Reference Pink Noise (-14 LUFS)" },
                        { "title": "1 kHz Calibration Sine" }
                    ]
                }),
            }],
        },
    ];
    encode_a2ui_messages_jsonl(&messages)
}

/// Build an inline conversational transcript + markdown + tool status card surface.
pub fn reference_agent_chat_transcript_jsonl(
    surface_id: &str,
    conversation_id: &str,
) -> Result<String, A2uiError> {
    let mut reply_args = BTreeMap::new();
    reply_args.insert("conversation_id".into(), lit_str(conversation_id));
    reply_args.insert("intent".into(), lit_str("run_diagnostics"));

    let messages = vec![
        A2uiMessage::CreateSurface {
            version: A2UI_PROTOCOL_VERSION.into(),
            surface_id: surface_id.into(),
            title: "Agent Session Summary".into(),
            catalog_ids: vec![
                A2UI_BASIC_CATALOG_ID.into(),
                A2UI_DOOFUSDOCK_CATALOG_ID.into(),
            ],
            placement: A2uiPlacement::Inline {
                conversation_id: conversation_id.to_owned(),
                turn_id: Some("turn-reference".into()),
                max_height_px: Some(320.0),
            },
            role: Some("agent_chat".into()),
        },
        A2uiMessage::UpdateComponents {
            surface_id: surface_id.into(),
            root_id: "chat_root".into(),
            components: vec![
                node(
                    "chat_root",
                    A2UI_BASIC_CATALOG_ID,
                    "Column",
                    [("gap_px", lit_num(6.0))],
                    ["tool_status", "summary_md", "transcript", "followup_btn"],
                ),
                node(
                    "tool_status",
                    A2UI_DOOFUSDOCK_CATALOG_ID,
                    "ToolStatusCard",
                    [
                        ("tool_name", lit_str("ecosystem.verify")),
                        ("status", path_prop("/chat/tool_status")),
                        ("summary", path_prop("/chat/tool_summary")),
                    ],
                    [],
                ),
                node(
                    "summary_md",
                    A2UI_DOOFUSDOCK_CATALOG_ID,
                    "MarkdownView",
                    [("markdown", path_prop("/chat/summary"))],
                    [],
                ),
                node(
                    "transcript",
                    A2UI_DOOFUSDOCK_CATALOG_ID,
                    "ChatTranscript",
                    [("messages", path_prop("/chat/messages"))],
                    [],
                ),
                node(
                    "followup_btn",
                    A2UI_BASIC_CATALOG_ID,
                    "Button",
                    [
                        ("label", lit_str("Re-run Checks")),
                        (
                            "accessible_label",
                            lit_str("Request agent diagnostics re-run"),
                        ),
                        ("action", call_prop("agent.request_check", reply_args)),
                    ],
                    [],
                ),
            ],
        },
        A2uiMessage::UpdateDataModel {
            surface_id: surface_id.into(),
            ops: vec![A2uiDataPatchOp::Set {
                path: "/chat".into(),
                value: json!({
                    "tool_status": "ok",
                    "tool_summary": "All capability contracts validated cleanly.",
                    "summary": "**Ecosystem Sync:** UCM manifest and catalog hashes match.",
                    "messages": [
                        { "role": "user", "text": "Verify downstream compatibility." },
                        { "role": "assistant", "text": "Validated 90 capabilities cleanly." }
                    ]
                }),
            }],
        },
    ];
    encode_a2ui_messages_jsonl(&messages)
}
