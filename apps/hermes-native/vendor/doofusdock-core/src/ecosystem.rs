//! Authoritative core facade projecting DoofusDock's UCM capability library,
//! A2UI v1.0 catalog, public crate inventory, and persisted schema versions into
//! `FrameworkCapabilityManifest` (never maintaining a second parallel registry).

use crate::{
    DockError, ErrorCode, discover_doofusdock_capabilities, export_doofusdock_a2ui_catalog,
};
use doofus_ucm::{
    CapabilityLibrary, FrameworkCapabilityManifest, PublicCrateSummary,
    default_functional_capability_library, export_framework_capability_manifest,
};
use std::collections::BTreeMap;

/// Authoritative list of public workspace crates exposed by DoofusDock 0.2.0.
pub fn builtin_public_crate_summaries() -> Vec<PublicCrateSummary> {
    let ver = env!("CARGO_PKG_VERSION").to_owned();
    vec![
        PublicCrateSummary {
            name: "doofus-ucm".into(),
            version: ver.clone(),
            role: "Universal Capability Map, semantics, planner, A2UI catalog & ecosystem manifests".into(),
            gui_independent: true,
        },
        PublicCrateSummary {
            name: "doofusdock-core".into(),
            version: ver.clone(),
            role: "Canonical LayoutDocument, DockingService, persistence, URNE, DebugBridge, ApplicationIR & A2UI surface adapter".into(),
            gui_independent: true,
        },
        PublicCrateSummary {
            name: "doofusdock-presentation".into(),
            version: ver.clone(),
            role: "Deterministic scene effects, Morph transitions, pointer/focus routing, vector paths".into(),
            gui_independent: true,
        },
        PublicCrateSummary {
            name: "doofusdock-audio".into(),
            version: ver.clone(),
            role: "Bounded real-time audio decode, 9-band biquad EQ & Hann FFT analysis".into(),
            gui_independent: true,
        },
        PublicCrateSummary {
            name: "doofus-assets".into(),
            version: ver.clone(),
            role: "Palette extraction, layout PNG segmentation & independent visual comparison metrics".into(),
            gui_independent: true,
        },
        PublicCrateSummary {
            name: "doofus-theme-compiler".into(),
            version: ver.clone(),
            role: "Theme/Layout/Application/A2UI-promotion compiler & verifier CLI".into(),
            gui_independent: false,
        },
        PublicCrateSummary {
            name: "doofusdock-host-egui".into(),
            version: ver.clone(),
            role: "Native floating viewport, monitor recovery & desktop host integration for egui".into(),
            gui_independent: false,
        },
        PublicCrateSummary {
            name: "doofusdock-render-egui".into(),
            version: ver.clone(),
            role: "CompiledThemeResources, universal themed_widgets, A2UI native surface renderer, SVG & optional WGPU shaders".into(),
            gui_independent: false,
        },
        PublicCrateSummary {
            name: "doofus-explorer".into(),
            version: ver.clone(),
            role: "CLI inspector exporting URNE v2, A2UI catalog, framework manifest & revision diffs".into(),
            gui_independent: true,
        },
        PublicCrateSummary {
            name: "doofusdock-demo".into(),
            version: ver,
            role: "Reference desktop workbench, Generic CompiledApplicationHost, live A2UI host & --self-check".into(),
            gui_independent: false,
        },
    ]
}

/// Authoritative map of versioned persisted / wire formats managed by DoofusDock.
pub fn builtin_persisted_schema_versions() -> BTreeMap<String, String> {
    BTreeMap::from([
        ("layout_document".into(), "v2".into()),
        ("workspace_preferences_envelope".into(), "v1".into()),
        ("profile_catalog".into(), "v1".into()),
        ("workspace_catalog".into(), "v1".into()),
        ("window_rules_set".into(), "v1".into()),
        ("theme_manifest".into(), "v3".into()),
        ("theme_ir".into(), "v2".into()),
        ("application_ir".into(), "v1".into()),
        ("application_package_manifest".into(), "v1".into()),
        ("urne_projection".into(), "v2".into()),
        ("debug_bridge_protocol".into(), "v1".into()),
        ("a2ui_protocol".into(), "1.0".into()),
        ("a2ui_surface_snapshot".into(), "v1".into()),
    ])
}

/// Export the canonical `FrameworkCapabilityManifest` directly from live UCM discovery,
/// functional capability library, and A2UI v1.0 catalog (single source of truth).
pub fn export_doofusdock_framework_manifest(
    git_revision: &str,
) -> Result<FrameworkCapabilityManifest, DockError> {
    let dock_lib = discover_doofusdock_capabilities()?;
    let func_lib = default_functional_capability_library();
    let a2ui_catalog = export_doofusdock_a2ui_catalog()?;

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

    export_framework_capability_manifest(
        &merged,
        &a2ui_catalog,
        git_revision,
        env!("CARGO_PKG_VERSION"),
        builtin_public_crate_summaries(),
        builtin_persisted_schema_versions(),
    )
    .map_err(|msg| {
        DockError::new(
            ErrorCode::SchemaError,
            msg,
            "export_doofusdock_framework_manifest",
        )
    })
}
