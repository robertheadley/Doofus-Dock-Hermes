//! Toolkit-independent A2UI v1.0 catalog export and surface protocol adapter.
//!
//! Single-authority guarantees:
//! - Catalog schemas are projected deterministically from `doofus-ucm`.
//! - Surface lifecycle emits canonical docking `Operation`s rather than
//!   mutating `LayoutDocument` directly.
//! - Renderer function calls enforce `PermissionManifestEntry` fail-closed.

pub mod adapters;
pub mod host;
pub mod pointer;
pub mod protocol;
pub mod reference_surfaces;
pub mod stream;
pub mod surface;
mod urne;

pub use adapters::*;
pub use host::*;
pub use pointer::*;
pub use protocol::*;
pub use reference_surfaces::*;
pub use stream::*;
pub use surface::*;
pub use urne::*;

use crate::{
    DockError, ErrorCode, canonical_themeable_components, discover_doofusdock_capabilities,
};
use doofus_ucm::{
    A2UI_DOOFUSDOCK_CATALOG_ID, A2uiCatalog, A2uiComponentSeed, A2uiPropertyDef, CapabilityLibrary,
    CapabilitySpec, default_functional_capability_library, export_a2ui_catalog,
};

fn seed_prop(
    name: &str,
    value_type: &str,
    required: bool,
    bindable: bool,
    description: &str,
) -> A2uiPropertyDef {
    A2uiPropertyDef {
        name: name.to_owned(),
        value_type: value_type.to_owned(),
        required,
        bindable,
        description: description.to_owned(),
    }
}

fn extension_component_seeds() -> Vec<A2uiComponentSeed> {
    vec![
        A2uiComponentSeed {
            catalog_id: A2UI_DOOFUSDOCK_CATALOG_ID.into(),
            component_type: "SpectrumDisplay".into(),
            ucm_id: "ui.audio.spectrum".into(),
            role: Some("visualization".into()),
            description: "Real-time FFT magnitude spectrum bound by capability stream ID.".into(),
            accepts_children: false,
            properties: vec![
                seed_prop(
                    "stream_id",
                    "string",
                    true,
                    false,
                    "Capability stream identifier.",
                ),
                seed_prop("db_min", "number", false, false, "Minimum decibel floor."),
                seed_prop("db_max", "number", false, false, "Maximum decibel ceiling."),
            ],
            events: vec![],
        },
        A2uiComponentSeed {
            catalog_id: A2UI_DOOFUSDOCK_CATALOG_ID.into(),
            component_type: "TelemetryCard".into(),
            ucm_id: "ui.telemetry.card".into(),
            role: Some("dashboard".into()),
            description: "KPI telemetry readout card bound via @path or telemetry stream.".into(),
            accepts_children: true,
            properties: vec![
                seed_prop("title", "string", true, true, "Metric title."),
                seed_prop("value", "string", true, true, "Formatted value (@path)."),
                seed_prop("unit", "string", false, true, "Display unit."),
            ],
            events: vec![],
        },
        A2uiComponentSeed {
            catalog_id: A2UI_DOOFUSDOCK_CATALOG_ID.into(),
            component_type: "PlaylistView".into(),
            ucm_id: "ui.audio.playlist".into(),
            role: Some("playlist".into()),
            description: "Ordered track list with selection and reorder triggers.".into(),
            accepts_children: false,
            properties: vec![
                seed_prop("items", "array", true, true, "Track items via @path."),
                seed_prop(
                    "active_index",
                    "integer",
                    false,
                    true,
                    "Active track index.",
                ),
            ],
            events: vec!["select".into(), "activate".into()],
        },
        A2uiComponentSeed {
            catalog_id: A2UI_DOOFUSDOCK_CATALOG_ID.into(),
            component_type: "ChatTranscript".into(),
            ucm_id: "ui.agent.chat_transcript".into(),
            role: Some("agent_chat".into()),
            description: "Agent conversation transcript panel for Doofus harness workflows.".into(),
            accepts_children: true,
            properties: vec![seed_prop(
                "messages",
                "array",
                true,
                true,
                "Structured chat turns via @path.",
            )],
            events: vec!["copy_message".into()],
        },
        A2uiComponentSeed {
            catalog_id: A2UI_DOOFUSDOCK_CATALOG_ID.into(),
            component_type: "MarkdownView".into(),
            ucm_id: "ui.document.markdown".into(),
            role: Some("document".into()),
            description: "Read-only structured Markdown viewer bound via @path.".into(),
            accepts_children: false,
            properties: vec![seed_prop(
                "markdown",
                "string",
                true,
                true,
                "Markdown text via @path.",
            )],
            events: vec![],
        },
        A2uiComponentSeed {
            catalog_id: A2UI_DOOFUSDOCK_CATALOG_ID.into(),
            component_type: "CodeDiffView".into(),
            ucm_id: "ui.document.code_diff".into(),
            role: Some("code_diff".into()),
            description: "Unified/side-by-side code diff inspector for agent edits.".into(),
            accepts_children: false,
            properties: vec![
                seed_prop("file_path", "string", true, true, "Target file path."),
                seed_prop(
                    "patch",
                    "string",
                    true,
                    true,
                    "Unified diff string via @path.",
                ),
            ],
            events: vec![],
        },
        A2uiComponentSeed {
            catalog_id: A2UI_DOOFUSDOCK_CATALOG_ID.into(),
            component_type: "FileTree".into(),
            ucm_id: "ui.file.tree".into(),
            role: Some("explorer".into()),
            description: "Workspace directory & file tree selector.".into(),
            accepts_children: false,
            properties: vec![
                seed_prop("nodes", "array", true, true, "Tree entries via @path."),
                seed_prop("selected_path", "string", false, true, "Selected path."),
                seed_prop(
                    "on_open",
                    "call",
                    false,
                    true,
                    "Optional permission-checked file open action; receives the selected path.",
                ),
            ],
            events: vec!["select".into(), "open".into()],
        },
        A2uiComponentSeed {
            catalog_id: A2UI_DOOFUSDOCK_CATALOG_ID.into(),
            component_type: "ToggleButton".into(),
            ucm_id: "ui.button".into(),
            role: Some("toggle_button".into()),
            description: "Button with persistent pressed state.".into(),
            accepts_children: false,
            properties: vec![
                seed_prop("label", "string", true, true, "Accessible toggle label."),
                seed_prop("pressed", "boolean", false, true, "Bound toggle state."),
                seed_prop(
                    "action",
                    "call",
                    false,
                    true,
                    "Optional action after activation.",
                ),
                seed_prop("disabled", "boolean", false, true, "Disables interaction."),
            ],
            events: vec!["press".into()],
        },
        A2uiComponentSeed {
            catalog_id: A2UI_DOOFUSDOCK_CATALOG_ID.into(),
            component_type: "StructuredForm".into(),
            ucm_id: "ui.docking.panel".into(),
            role: Some("form".into()),
            description: "Validated multi-field agent input form submitting an @call action."
                .into(),
            accepts_children: true,
            properties: vec![
                seed_prop("title", "string", false, true, "Optional form heading."),
                seed_prop(
                    "on_submit",
                    "call",
                    false,
                    true,
                    "Submission @call binding.",
                ),
            ],
            events: vec!["submit".into()],
        },
        A2uiComponentSeed {
            catalog_id: A2UI_DOOFUSDOCK_CATALOG_ID.into(),
            component_type: "ToolStatusCard".into(),
            ucm_id: "ui.agent.tool_status".into(),
            role: Some("tool_status".into()),
            description: "Agent tool execution progress, status badge, and error diagnostics card."
                .into(),
            accepts_children: false,
            properties: vec![
                seed_prop(
                    "tool_name",
                    "string",
                    true,
                    true,
                    "Invoked tool identifier.",
                ),
                seed_prop(
                    "status",
                    "string",
                    true,
                    true,
                    "pending | running | ok | error",
                ),
                seed_prop("summary", "string", false, true, "Concise status text."),
            ],
            events: vec![],
        },
    ]
}

/// Discover the authoritative UCM capability library used by the DoofusDock A2UI catalog.
///
/// Dock/UI capabilities take precedence when an identifier appears in both source
/// libraries, matching the catalog export's historical merge order.
pub fn discover_doofusdock_a2ui_capability_library() -> Result<CapabilityLibrary, DockError> {
    let dock_lib = discover_doofusdock_capabilities()?;
    let func_lib = default_functional_capability_library();
    let mut merged = CapabilityLibrary::new();
    for spec in dock_lib
        .capabilities
        .values()
        .chain(func_lib.capabilities.values())
    {
        if merged.get(&spec.id).is_none() {
            merged
                .register(spec.clone())
                .map_err(|msg| DockError::new(ErrorCode::SchemaError, msg, spec.id.clone()))?;
        }
    }

    Ok(merged)
}

/// Export the authoritative A2UI v1.0 catalog by merging UCM docking/UI discovery,
/// functional capabilities, and `canonical_themeable_components()` metadata.
pub fn export_doofusdock_a2ui_catalog() -> Result<A2uiCatalog, DockError> {
    export_doofusdock_a2ui_catalog_with_capabilities(&[])
}

/// Export the authoritative catalog with host-owned capabilities included in its
/// UCM projection. The same catalog must be passed to both the surface adapter
/// and renderer so extension functions validate and render consistently.
pub fn export_doofusdock_a2ui_catalog_with_capabilities(
    host_capabilities: &[CapabilitySpec],
) -> Result<A2uiCatalog, DockError> {
    let mut merged = discover_doofusdock_a2ui_capability_library()?;
    for spec in host_capabilities {
        if merged.get(&spec.id).is_some() {
            return Err(DockError::new(
                ErrorCode::SchemaError,
                "Host capability conflicts with a discovered capability.",
                spec.id.clone(),
            ));
        }
        merged
            .register(spec.clone())
            .map_err(|msg| DockError::new(ErrorCode::SchemaError, msg, spec.id.clone()))?;
    }
    let _themeable = canonical_themeable_components()?;

    export_a2ui_catalog(&merged, &extension_component_seeds()).map_err(|msg| {
        DockError::new(
            ErrorCode::SchemaError,
            msg,
            "export_doofusdock_a2ui_catalog",
        )
    })
}
