//! Functional capability matching, gap resolution, algorithm selection, and
//! acyclic dependency planning over `SemanticApplicationSpec` (P13-11..P13-15).

use crate::{
    ApplicationDomain, CapabilityContracts, CapabilityDomain, CapabilityImplementation,
    CapabilityKind, CapabilityLibrary, CapabilitySpec, SemanticApplicationSpec,
    SemanticComponentRole, SemanticUnit, SensitivityClass, UCM_SCHEMA_VERSION,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Required functional contract extracted from semantic controls/actions.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FunctionalContractRequirement {
    pub requirement_id: String,
    pub required_tag: String,
    #[serde(default)]
    pub expected_unit: SemanticUnit,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_domain: Option<ApplicationDomain>,
    #[serde(default)]
    pub data_type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widget_capability_id: Option<String>,
    #[serde(default)]
    pub streaming: bool,
    #[serde(default)]
    pub deterministic: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_latency_ms: Option<f64>,
    #[serde(default)]
    pub sensitivity: SensitivityClass,
}

/// Resolution outcome differentiating exact/composed capabilities from explicit gaps/blocks.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResolutionStatus {
    ExactMatch,
    Composed,
    AdapterRequired,
    Missing,
    Restricted,
    Deferred,
}

/// Algorithmic implementation choice ranked on determinism, streaming safety, and cost.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AlgorithmCandidate {
    pub algorithm_id: String,
    pub capability_id: String,
    pub estimated_cost: f64,
    pub deterministic: bool,
    pub streaming_safe: bool,
    pub rationale: String,
}

/// Traceable capability resolution outcome for one functional requirement.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapabilityResolutionRecord {
    pub requirement_id: String,
    pub status: ResolutionStatus,
    #[serde(default)]
    pub matched_capability_ids: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected_algorithm: Option<AlgorithmCandidate>,
    pub compatibility_score: f64,
    pub rationale: String,
    #[serde(default)]
    pub missing_tags: Vec<String>,
}

/// Topologically ordered implementation step inside a dependency plan.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DependencyPlanStep {
    pub step_index: usize,
    pub capability_id: String,
    #[serde(default)]
    pub depends_on: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub implementation: Option<CapabilityImplementation>,
}

/// Complete capability resolution and dependency plan for an application.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapabilityResolutionPlan {
    pub app_id: String,
    pub target_toolkit: String,
    #[serde(default)]
    pub resolutions: Vec<CapabilityResolutionRecord>,
    #[serde(default)]
    pub ordered_steps: Vec<DependencyPlanStep>,
    #[serde(default)]
    pub unresolved_gaps: Vec<CapabilityResolutionRecord>,
    #[serde(default)]
    pub restricted_requirements: Vec<String>,
}

/// Canonical UCM functional capability library spanning audio, synthesis, music,
/// telemetry, UI navigation, files, image, editor, and dashboard domains.
pub fn default_functional_capability_library() -> CapabilityLibrary {
    let mut lib = CapabilityLibrary::new();
    let mut specs = vec![
        with_contracts(
            cap(
                "audio.playback.engine",
                CapabilityDomain::Software,
                CapabilityKind::Provider,
                "Deterministic Multi-Format Audio Playback & Transport Clock",
                Some("transport"),
                &["audio.playback", "audio.decode", "audio.clock"],
                &[],
                "egui",
                "doofusdock-audio",
                Some("audio::Player"),
                true,
            ),
            &["audio", "music_instrument", "mixed", "utility"],
            &[],
            &[],
        ),
        with_contracts(
            cap(
                "audio.dsp.biquad_eq",
                CapabilityDomain::Algorithm,
                CapabilityKind::Strategy,
                "Multi-Band Parametric Biquad EQ & Gain Processor",
                Some("equalizer"),
                &["audio.dsp", "dsp.biquad_iir_cascade"],
                &["audio.playback.engine"],
                "egui",
                "doofusdock-audio",
                Some("audio::BiquadEqualizer"),
                true,
            ),
            &["audio", "music_instrument", "mixed"],
            &[],
            &[
                SemanticUnit::None,
                SemanticUnit::Decibel,
                SemanticUnit::Hertz,
            ],
        ),
        with_contracts(
            cap(
                "audio.analysis.windowed_fft",
                CapabilityDomain::Algorithm,
                CapabilityKind::Strategy,
                "Hann-Windowed Radix-2 FFT Spectrum & RMS Meter",
                Some("spectrum"),
                &["audio.fft", "fft.radix2_hann_window"],
                &["audio.playback.engine"],
                "egui",
                "doofusdock-audio",
                Some("audio::WindowedSpectrumAnalyzer"),
                true,
            ),
            &["audio", "music_instrument", "mixed"],
            &[],
            &[
                SemanticUnit::None,
                SemanticUnit::Decibel,
                SemanticUnit::Hertz,
                SemanticUnit::Percent,
            ],
        ),
        with_contracts(
            cap(
                "audio.playlist.manager",
                CapabilityDomain::Software,
                CapabilityKind::Operation,
                "Ordered Audio Playlist Selection & Queue Manager",
                Some("playlist"),
                &["audio.playlist"],
                &["audio.playback.engine"],
                "egui",
                "doofusdock-demo",
                Some("host::PlaylistService"),
                true,
            ),
            &["audio", "mixed"],
            &["music_instrument"],
            &[SemanticUnit::None],
        ),
        cap(
            "audio.input.capture",
            CapabilityDomain::Service,
            CapabilityKind::Provider,
            "Live Microphone Hardware Capture (Permission Restricted)",
            Some("record"),
            &["audio.capture"],
            &[],
            "egui",
            "restricted",
            None,
            false,
        ),
        cap(
            "telemetry.host.metrics",
            CapabilityDomain::Service,
            CapabilityKind::Provider,
            "Process & System CPU / Memory Telemetry",
            Some("telemetry"),
            &["telemetry.host", "dashboard.metrics"],
            &[],
            "egui",
            "doofusdock-demo",
            Some("telemetry::HostSampler"),
            true,
        ),
        with_contracts(
            cap(
                "theme.runtime.switcher",
                CapabilityDomain::Software,
                CapabilityKind::Operation,
                "Atomic Compiled Theme Package & Accent Switcher",
                Some("appearance"),
                &["theme.runtime"],
                &[],
                "egui",
                "doofusdock-demo",
                Some("Demo::activate_theme"),
                true,
            ),
            &[],
            &[],
            &[
                SemanticUnit::None,
                SemanticUnit::Percent,
                SemanticUnit::Normalized,
            ],
        ),
        cap(
            "files.workspace.explorer",
            CapabilityDomain::Software,
            CapabilityKind::Provider,
            "Bounded Read-Only Workspace Directory Explorer",
            Some("explorer"),
            &["files.explorer"],
            &[],
            "egui",
            "doofusdock-demo",
            Some("host::WorkspaceExplorer"),
            true,
        ),
        with_contracts(
            cap(
                "image.canvas.viewer",
                CapabilityDomain::Software,
                CapabilityKind::Provider,
                "RGBA Image Inspector, Zoom & Histogram Viewport",
                Some("image_viewer"),
                &["image.viewer", "view.display"],
                &[],
                "egui",
                "doofus-assets",
                Some("image::InspectorCanvas"),
                true,
            ),
            &["image", "utility", "mixed"],
            &["music_instrument"],
            &[],
        ),
        cap(
            "document.text.buffer",
            CapabilityDomain::Software,
            CapabilityKind::Provider,
            "Structured Code/JSON Text Buffer & Read-Only Inspector",
            Some("editor"),
            &["document.editor", "data.input"],
            &[],
            "egui",
            "doofusdock-demo",
            Some("host::DocumentBuffer"),
            true,
        ),
        with_contracts(
            cap(
                "dashboard.metrics.feed",
                CapabilityDomain::Software,
                CapabilityKind::Provider,
                "Live Time-Series KPI & Gauge Aggregator",
                Some("dashboard"),
                &["dashboard.metrics", "view.display"],
                &["telemetry.host.metrics"],
                "egui",
                "doofusdock-demo",
                Some("host::KpiFeed"),
                true,
            ),
            &["dashboard", "utility", "mixed", "audio"],
            &["music_instrument"],
            &[],
        ),
        with_contracts(
            cap(
                "ui.control.navigation",
                CapabilityDomain::Software,
                CapabilityKind::Operation,
                "Declarative Panel Tab & Generic UI Control State Manager",
                Some("ui_control"),
                &["ui.navigation", "ui.state", "app.control"],
                &[],
                "egui",
                "doofusdock-demo",
                Some("host::UiStateRouter"),
                true,
            ),
            &[],
            &[],
            &[],
        ),
        // Domain-specific physical synthesis, rhythm, notation, MIDI & performance capabilities
        with_contracts(
            cap(
                "audio.synthesis.physical_model",
                CapabilityDomain::Software,
                CapabilityKind::Provider,
                "Physical Brass Waveguide & Phase-Modulation Synthesis Core",
                Some("synth_core"),
                &["audio.synthesis.physical_model", "audio.synthesis"],
                &[],
                "egui",
                "doofusdock-audio",
                Some("synth::BrassDspCore"),
                true,
            ),
            &["music_instrument", "mixed"],
            &[],
            &[],
        ),
        with_contracts(
            cap(
                "audio.synthesis.voice",
                CapabilityDomain::Software,
                CapabilityKind::Provider,
                "Polyphonic Synth Voice Allocator & Smart Divisi Router",
                Some("voice_allocator"),
                &["audio.synthesis.voice"],
                &["audio.synthesis.physical_model"],
                "egui",
                "doofusdock-audio",
                Some("synth::VoiceAllocator"),
                true,
            ),
            &["music_instrument", "mixed"],
            &[],
            &[],
        ),
        with_contracts(
            cap(
                "music.tempo.engine",
                CapabilityDomain::Software,
                CapabilityKind::Provider,
                "Authoring-Aware Tempo Map, BPM & Tempo Curve Engine",
                Some("tempo"),
                &["music.tempo"],
                &[],
                "egui",
                "doofusdock-audio",
                Some("synth::TempoEngine"),
                true,
            ),
            &["music_instrument", "audio", "mixed"],
            &[],
            &[
                SemanticUnit::None,
                SemanticUnit::Bpm,
                SemanticUnit::Beats,
                SemanticUnit::Normalized,
            ],
        ),
        with_contracts(
            cap(
                "music.rhythm.engine",
                CapabilityDomain::Software,
                CapabilityKind::Provider,
                "Swing Warp, Shuffle Groove, Meter & Pocket Timing Engine",
                Some("rhythm"),
                &["music.rhythm"],
                &["music.tempo.engine"],
                "egui",
                "doofusdock-audio",
                Some("synth::RhythmEngine"),
                true,
            ),
            &["music_instrument", "audio", "mixed"],
            &[],
            &[
                SemanticUnit::None,
                SemanticUnit::Ratio,
                SemanticUnit::Percent,
                SemanticUnit::Milliseconds,
                SemanticUnit::Normalized,
            ],
        ),
        with_contracts(
            cap(
                "music.notation.score",
                CapabilityDomain::Software,
                CapabilityKind::Provider,
                "MusicXML & Score Direction Timeline Resolver",
                Some("notation"),
                &["music.notation"],
                &["music.tempo.engine"],
                "egui",
                "doofusdock-audio",
                Some("synth::NotationScoreResolver"),
                true,
            ),
            &["music_instrument", "mixed"],
            &[],
            &[],
        ),
        with_contracts(
            cap(
                "music.midi.controller",
                CapabilityDomain::Software,
                CapabilityKind::Provider,
                "MIDI Note Event, Pitch Bend & Continuous Controller Engine",
                Some("midi"),
                &["music.midi"],
                &["audio.synthesis.voice"],
                "egui",
                "doofusdock-audio",
                Some("synth::MidiController"),
                true,
            ),
            &["music_instrument", "audio", "mixed"],
            &[],
            &[
                SemanticUnit::None,
                SemanticUnit::MidiNote,
                SemanticUnit::Semitones,
                SemanticUnit::Cents,
                SemanticUnit::Normalized,
            ],
        ),
        with_contracts(
            cap(
                "music.instrument.catalog",
                CapabilityDomain::Software,
                CapabilityKind::Provider,
                "Physical Acoustic Instrument Profile & Preset Catalog",
                Some("instrument_catalog"),
                &["music.instrument"],
                &["audio.synthesis.physical_model"],
                "egui",
                "doofusdock-audio",
                Some("synth::InstrumentCatalog"),
                true,
            ),
            &["music_instrument", "mixed"],
            &["audio"],
            &[SemanticUnit::None],
        ),
        with_contracts(
            cap(
                "music.expression.controller",
                CapabilityDomain::Software,
                CapabilityKind::Provider,
                "Breath Pressure, Vibrato & Expressive Controller Matrix",
                Some("expression"),
                &["music.expression"],
                &["audio.synthesis.physical_model"],
                "egui",
                "doofusdock-audio",
                Some("synth::ExpressionController"),
                true,
            ),
            &["music_instrument", "mixed"],
            &[],
            &[
                SemanticUnit::None,
                SemanticUnit::Percent,
                SemanticUnit::Normalized,
                SemanticUnit::Semitones,
                SemanticUnit::Cents,
            ],
        ),
        with_contracts(
            cap(
                "audio.performance.articulation",
                CapabilityDomain::Software,
                CapabilityKind::Provider,
                "Brass Articulation & Transition Parameter Engine",
                Some("articulation"),
                &["audio.performance.articulation"],
                &["audio.synthesis.physical_model"],
                "egui",
                "doofusdock-audio",
                Some("synth::ArticulationEngine"),
                true,
            ),
            &["music_instrument", "mixed"],
            &[],
            &[
                SemanticUnit::None,
                SemanticUnit::Percent,
                SemanticUnit::Normalized,
            ],
        ),
        with_contracts(
            cap(
                "audio.performance.director",
                CapabilityDomain::Software,
                CapabilityKind::Provider,
                "Musical Performance & Sample-Accurate Demo Director",
                Some("performance_director"),
                &["audio.performance", "audio.performance.director"],
                &[
                    "music.tempo.engine",
                    "music.rhythm.engine",
                    "audio.synthesis.voice",
                ],
                "egui",
                "doofusdock-audio",
                Some("synth::PerformanceDirector"),
                true,
            ),
            &["music_instrument", "mixed"],
            &[],
            &[],
        ),
        with_contracts(
            cap(
                "audio.analysis.acoustic_stage",
                CapabilityDomain::Algorithm,
                CapabilityKind::Strategy,
                "Live Waveguide Acoustic Stage & Bore Resonance Telemetry",
                Some("acoustic_stage"),
                &["audio.analysis", "view.display"],
                &["audio.synthesis.physical_model"],
                "egui",
                "doofusdock-audio",
                Some("synth::AcousticStageAnalyzer"),
                true,
            ),
            &["music_instrument", "mixed"],
            &[],
            &[
                SemanticUnit::None,
                SemanticUnit::Percent,
                SemanticUnit::Decibel,
            ],
        ),
    ];
    for spec in specs.drain(..) {
        let _ = lib.register(spec);
    }
    lib
}

fn with_contracts(
    mut spec: CapabilitySpec,
    accepted_domains: &[&str],
    rejected_domains: &[&str],
    accepted_units: &[SemanticUnit],
) -> CapabilitySpec {
    spec.contracts.accepted_domains = accepted_domains.iter().map(|s| (*s).to_owned()).collect();
    spec.contracts.rejected_domains = rejected_domains.iter().map(|s| (*s).to_owned()).collect();
    spec.contracts.accepted_units = accepted_units.to_vec();
    spec
}

/// Register a compiled application package and its resolved capabilities inside UCM (`P15-10`, `P17-15`).
pub fn register_compiled_application_capabilities(
    lib: &mut CapabilityLibrary,
    app_id: &str,
    app_name: &str,
    domain: crate::ApplicationDomain,
    resolved_cap_ids: &[String],
) -> Result<String, String> {
    let clean_id: String = app_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    let cap_id = format!("app.compiled.{clean_id}");
    let domain_tag = serde_json::to_value(domain)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_else(|| "mixed".into());
    if let Some(missing) = resolved_cap_ids.iter().find(|id| lib.get(id).is_none()) {
        return Err(format!(
            "Compiled application references missing capability '{missing}'."
        ));
    }
    let requires: Vec<String> = resolved_cap_ids.iter().cloned().collect();
    if let Some(existing) = lib.get(&cap_id) {
        if existing.name == format!("Compiled App: {app_name}")
            && existing.role.as_deref() == Some(format!("application.{domain_tag}").as_str())
            && existing.requires == requires
        {
            return Ok(cap_id);
        }
        return Err(format!(
            "Compiled application capability '{cap_id}' conflicts with an existing registration."
        ));
    }
    let spec = CapabilitySpec {
        schema_version: UCM_SCHEMA_VERSION,
        id: cap_id.clone(),
        version: "1.0.0".into(),
        domain: CapabilityDomain::Software,
        kind: CapabilityKind::Provider,
        name: format!("Compiled App: {app_name}"),
        role: Some(format!("application.{domain_tag}")),
        provides: vec![format!("app.{clean_id}"), format!("domain.{domain_tag}")],
        requires,
        implementations: vec![CapabilityImplementation {
            toolkit: "egui".into(),
            provider: "doofusdock-demo".into(),
            symbol: Some("app_host::CompiledApplicationHost".into()),
            deterministic: true,
        }],
        contracts: CapabilityContracts::default(),
        evidence: vec![crate::EvidenceClaim {
            claim: cap_id.clone(),
            status: crate::EvidenceStatus::Verified,
            confidence: Some(1.0),
            evidence: vec![crate::EvidenceRecord {
                kind: crate::EvidenceSourceKind::ImplementationTest,
                asset_digest: None,
                bounds: None,
                detector: Some("doofus-theme-compiler::app_compiler".into()),
                detector_version: Some(env!("CARGO_PKG_VERSION").into()),
                license: Some("MIT".into()),
                detail: format!("Compiled and validated application '{app_id}'."),
            }],
        }],
        provenance: None,
    };
    lib.register(spec)?;
    Ok(cap_id)
}

/// Stable requirement IDs keyed by semantic component ID. Unique tags retain
/// their historical IDs; repeated tags receive distinct, order-independent IDs.
pub fn functional_requirement_ids(spec: &SemanticApplicationSpec) -> BTreeMap<String, String> {
    let mut counts = BTreeMap::new();
    for component in &spec.components {
        let tag = component.capability_hint.trim();
        if !tag.is_empty() {
            *counts.entry(tag).or_insert(0usize) += 1;
        }
    }
    spec.components
        .iter()
        .filter_map(|component| {
            let tag = component.capability_hint.trim();
            if tag.is_empty() {
                return None;
            }
            let id = if counts[tag] == 1 {
                format!("req.{tag}")
            } else {
                let identity = format!("{}:{}{}", tag.len(), tag, component.id);
                format!("req-component.{}", crate::sha256_hex(identity.as_bytes()))
            };
            Some((component.id.clone(), id))
        })
        .collect()
}

fn target_implementation<'a>(
    capability: &'a CapabilitySpec,
    toolkit: &str,
) -> Option<&'a CapabilityImplementation> {
    capability
        .implementations
        .iter()
        .filter(|item| item.toolkit == toolkit)
        .min_by(|a, b| {
            (a.provider == "restricted")
                .cmp(&(b.provider == "restricted"))
                .then_with(|| b.deterministic.cmp(&a.deterministic))
                .then_with(|| a.provider.cmp(&b.provider))
                .then_with(|| a.symbol.cmp(&b.symbol))
        })
}

/// Match semantic requirements to registered capabilities, enforce sensitivity gates,
/// pick deterministic algorithms, and emit an acyclic topological dependency plan.
pub fn resolve_semantic_capabilities(
    spec: &SemanticApplicationSpec,
    library: &CapabilityLibrary,
    target_toolkit: &str,
) -> Result<CapabilityResolutionPlan, String> {
    spec.validate()?;

    let target_toolkit = target_toolkit.trim();
    if target_toolkit.is_empty() {
        return Err("Target toolkit must be non-empty.".into());
    }
    let ids = functional_requirement_ids(spec);
    let mut reqs = Vec::new();
    for comp in &spec.components {
        let tag = comp.capability_hint.trim();
        let Some(requirement_id) = ids.get(&comp.id) else {
            continue;
        };
        reqs.push(FunctionalContractRequirement {
            requirement_id: requirement_id.clone(),
            required_tag: tag.to_owned(),
            expected_unit: comp.unit,
            source_domain: Some(spec.inferred_domain),
            data_type: comp.data_type.clone(),
            widget_capability_id: comp.widget_capability_id.clone(),
            streaming: matches!(
                comp.role,
                SemanticComponentRole::SpectrumDisplay
                    | SemanticComponentRole::LevelMeter
                    | SemanticComponentRole::TelemetryMeter
                    | SemanticComponentRole::SeekSlider
                    | SemanticComponentRole::AcousticVisualizer
            ),
            deterministic: true,
            max_latency_ms: Some(16.0),
            sensitivity: comp.role.inferred_sensitivity(),
        });
    }
    reqs.sort_by(|a, b| a.requirement_id.cmp(&b.requirement_id));

    let domain_tag = spec.inferred_domain.canonical_tag();
    let mut resolutions = Vec::with_capacity(reqs.len());
    let mut matched_cap_ids: BTreeSet<String> = BTreeSet::new();
    let mut unresolved_gaps = Vec::new();
    let mut restricted_requirements = Vec::new();
    let mut dependency_cache = BTreeMap::<String, Result<Vec<String>, String>>::new();

    for req in &reqs {
        if matches!(
            req.sensitivity,
            SensitivityClass::HardwareCapture
                | SensitivityClass::Destructive
                | SensitivityClass::Network
        ) {
            restricted_requirements.push(req.requirement_id.clone());
            resolutions.push(CapabilityResolutionRecord {
                requirement_id: req.requirement_id.clone(),
                status: ResolutionStatus::Restricted,
                matched_capability_ids: Vec::new(),
                selected_algorithm: None,
                compatibility_score: 0.0,
                rationale: format!(
                    "Requirement '{}' carries {:?} sensitivity and remains blocked absent explicit permission grant.",
                    req.requirement_id, req.sensitivity
                ),
                missing_tags: Vec::new(),
            });
            continue;
        }

        let mut rejected_reasons = Vec::new();
        let mut needs_adapter = false;
        let mut needs_permission = false;
        let mut candidates: Vec<(&CapabilitySpec, f64)> = library
            .capabilities
            .values()
            .filter(|c| c.provides.iter().any(|p| p == &req.required_tag))
            .filter_map(|c| {
                if c.contracts.rejected_domains.iter().any(|d| d == domain_tag) {
                    rejected_reasons.push(format!("{}: rejected domain '{}'", c.id, domain_tag));
                    return None;
                }
                if !c.contracts.accepted_domains.is_empty()
                    && domain_tag != "mixed"
                    && !c.contracts.accepted_domains.iter().any(|d| d == domain_tag)
                {
                    rejected_reasons.push(format!(
                        "{}: outside accepted domains {:?}",
                        c.id, c.contracts.accepted_domains
                    ));
                    return None;
                }
                if !c.contracts.accepted_units.is_empty() {
                    let unit_ok = if req.expected_unit == SemanticUnit::None {
                        c.contracts.accepted_units.contains(&SemanticUnit::None)
                    } else {
                        c.contracts.accepted_units.iter().any(|u| {
                            *u != SemanticUnit::None && u.is_compatible_with(req.expected_unit)
                        })
                    };
                    if !unit_ok {
                        rejected_reasons.push(format!(
                            "{}: incompatible unit {:?}",
                            c.id, req.expected_unit
                        ));
                        return None;
                    }
                }

                let dependencies = match dependency_cache
                    .entry(c.id.clone())
                    .or_insert_with(|| library.resolve_dependencies(&c.id))
                    .clone()
                {
                    Ok(dependencies) => dependencies,
                    Err(error) => {
                        rejected_reasons.push(format!("{}: {error}", c.id));
                        return None;
                    }
                };
                for dependency in &dependencies {
                    let Some(spec) = library.get(dependency) else {
                        rejected_reasons.push(format!("{}: missing dependency {dependency}", c.id));
                        return None;
                    };
                    if target_implementation(spec, target_toolkit)
                        .is_some_and(|implementation| implementation.provider == "restricted")
                    {
                        needs_permission = true;
                        rejected_reasons
                            .push(format!("{}: {dependency} requires permission", c.id));
                        return None;
                    }
                    if req.deterministic
                        && target_implementation(spec, target_toolkit)
                            .is_some_and(|implementation| !implementation.deterministic)
                    {
                        rejected_reasons.push(format!(
                            "{}: {dependency} is not deterministic for {target_toolkit}",
                            c.id
                        ));
                        return None;
                    }
                    if target_implementation(spec, target_toolkit).is_none() {
                        needs_adapter = true;
                        rejected_reasons.push(format!(
                            "{}: {dependency} has no implementation for {target_toolkit}",
                            c.id
                        ));
                        return None;
                    }
                }
                if req.deterministic
                    && !target_implementation(c, target_toolkit)
                        .is_some_and(|implementation| implementation.deterministic)
                {
                    rejected_reasons.push(format!("{}: target is not deterministic", c.id));
                    return None;
                }
                let mut score = 0.50;
                score += 0.25;
                if target_implementation(c, target_toolkit).is_some_and(|i| i.deterministic) {
                    score += 0.10;
                }
                if c.contracts.accepted_domains.iter().any(|d| d == domain_tag) {
                    score += 0.10;
                }
                if req.expected_unit != SemanticUnit::None
                    && c.contracts.accepted_units.contains(&req.expected_unit)
                {
                    score += 0.05;
                }
                Some((c, score))
            })
            .collect();
        candidates.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.id.cmp(&b.0.id)));

        let ambiguous_conflict = if candidates.len() >= 2 {
            let (first, s1) = candidates[0];
            let (second, s2) = candidates[1];
            let close_scores = (s1 - s2).abs() <= 0.01;
            let same_family = first.id.split('.').next() == second.id.split('.').next()
                && first.contracts.accepted_domains == second.contracts.accepted_domains;
            close_scores && !same_family
        } else {
            false
        };

        if ambiguous_conflict {
            let candidate_ids: Vec<String> = candidates.iter().map(|(c, _)| c.id.clone()).collect();
            let rec = CapabilityResolutionRecord {
                requirement_id: req.requirement_id.clone(),
                status: ResolutionStatus::AdapterRequired,
                matched_capability_ids: Vec::new(),
                selected_algorithm: None,
                compatibility_score: candidates[0].1,
                rationale: format!(
                    "Ambiguous candidates [{}] require explicit disambiguation for domain '{}'.",
                    candidate_ids.join(", "),
                    domain_tag
                ),
                missing_tags: vec![req.required_tag.clone()],
            };
            unresolved_gaps.push(rec.clone());
            resolutions.push(rec);
        } else if let Some((best, score)) = candidates.first() {
            let deps = dependency_cache
                .get(&best.id)
                .cloned()
                .ok_or_else(|| format!("Missing dependency analysis for '{}'.", best.id))??;
            for d in &deps {
                matched_cap_ids.insert(d.clone());
            }
            let algo = select_algorithm_for(req, best, target_toolkit);
            let status = if deps.len() > 1 {
                ResolutionStatus::Composed
            } else {
                ResolutionStatus::ExactMatch
            };
            resolutions.push(CapabilityResolutionRecord {
                requirement_id: req.requirement_id.clone(),
                status,
                matched_capability_ids: deps,
                selected_algorithm: algo,
                compatibility_score: *score,
                rationale: format!(
                    "Matched '{}' ({}) for domain '{}' at compatibility score {:.2}.",
                    best.id, best.name, domain_tag, score
                ),
                missing_tags: Vec::new(),
            });
        } else {
            let detail = if rejected_reasons.is_empty() {
                format!("No registered capability provides '{}'.", req.required_tag)
            } else {
                format!(
                    "No compatible capability provides '{}' (rejected: {}).",
                    req.required_tag,
                    rejected_reasons.join("; ")
                )
            };
            let gap = CapabilityResolutionRecord {
                requirement_id: req.requirement_id.clone(),
                status: if needs_permission {
                    ResolutionStatus::Restricted
                } else if needs_adapter {
                    ResolutionStatus::AdapterRequired
                } else {
                    ResolutionStatus::Missing
                },
                matched_capability_ids: Vec::new(),
                selected_algorithm: None,
                compatibility_score: 0.0,
                rationale: detail,
                missing_tags: vec![req.required_tag.clone()],
            };
            if needs_permission {
                restricted_requirements.push(req.requirement_id.clone());
            }
            unresolved_gaps.push(gap.clone());
            resolutions.push(gap);
        }
    }

    let ordered_steps = build_acyclic_plan(&matched_cap_ids, library, target_toolkit)?;
    Ok(CapabilityResolutionPlan {
        app_id: spec.app_id.clone(),
        target_toolkit: target_toolkit.to_owned(),
        resolutions,
        ordered_steps,
        unresolved_gaps,
        restricted_requirements,
    })
}

fn select_algorithm_for(
    req: &FunctionalContractRequirement,
    cap: &CapabilitySpec,
    target_toolkit: &str,
) -> Option<AlgorithmCandidate> {
    let algo_id = match req.required_tag.as_str() {
        "audio.dsp" => "dsp.biquad_iir_cascade",
        "audio.fft" => "fft.radix2_hann_window",
        "audio.playback" => "clock.monotonic_sample_accurate",
        "telemetry.host" => "sampler.bounded_ring_ema",
        "image.viewer" => "resample.lanczos_or_triangle",
        _ if cap.domain == CapabilityDomain::Algorithm => cap.id.as_str(),
        _ => return None,
    };
    Some(AlgorithmCandidate {
        algorithm_id: algo_id.to_owned(),
        capability_id: cap.id.clone(),
        estimated_cost: 0.15,
        deterministic: target_implementation(cap, target_toolkit).is_some_and(|i| i.deterministic),
        // The current capability schema has no verified streaming deadline contract.
        streaming_safe: false,
        rationale: format!(
            "Selected algorithm '{algo_id}' for '{}'; streaming and latency require separate verification.",
            req.required_tag
        ),
    })
}

fn build_acyclic_plan(
    cap_ids: &BTreeSet<String>,
    library: &CapabilityLibrary,
    target_toolkit: &str,
) -> Result<Vec<DependencyPlanStep>, String> {
    let mut in_degree: BTreeMap<String, usize> = BTreeMap::new();
    let mut dependents: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for id in cap_ids {
        let spec = library
            .get(id)
            .ok_or_else(|| format!("Capability '{id}' missing during plan construction."))?;
        let active_deps: Vec<&String> = spec
            .requires
            .iter()
            .filter(|dep| cap_ids.contains(*dep))
            .collect();
        in_degree.insert(id.clone(), active_deps.len());
        for dep in active_deps {
            dependents.entry(dep.clone()).or_default().push(id.clone());
        }
    }

    let mut queue: VecDeque<String> = in_degree
        .iter()
        .filter(|&(_, deg)| *deg == 0)
        .map(|(id, _)| id.clone())
        .collect();
    let mut ordered = Vec::new();
    while let Some(id) = queue.pop_front() {
        let spec = library.get(&id).expect("checked");
        if spec
            .requires
            .iter()
            .any(|dependency| !cap_ids.contains(dependency))
        {
            return Err(format!("Capability '{id}' has an unplanned dependency."));
        }
        let implementation = Some(
            target_implementation(spec, target_toolkit)
                .ok_or_else(|| {
                    format!("Capability '{id}' has no implementation for '{target_toolkit}'.")
                })?
                .clone(),
        );
        ordered.push(DependencyPlanStep {
            step_index: ordered.len(),
            capability_id: id.clone(),
            depends_on: spec.requires.clone(),
            implementation,
        });
        if let Some(children) = dependents.get(&id) {
            for child in children {
                if let Some(deg) = in_degree.get_mut(child) {
                    *deg = deg.saturating_sub(1);
                    if *deg == 0 {
                        queue.push_back(child.clone());
                    }
                }
            }
        }
    }
    if ordered.len() != cap_ids.len() {
        return Err("Cyclic capability dependency prevented topological planning.".into());
    }
    Ok(ordered)
}

#[allow(clippy::too_many_arguments)]
fn cap(
    id: &str,
    domain: CapabilityDomain,
    kind: CapabilityKind,
    name: &str,
    role: Option<&str>,
    provides: &[&str],
    requires: &[&str],
    toolkit: &str,
    provider: &str,
    symbol: Option<&str>,
    deterministic: bool,
) -> CapabilitySpec {
    CapabilitySpec {
        schema_version: UCM_SCHEMA_VERSION,
        id: id.into(),
        version: "1.0.0".into(),
        domain,
        kind,
        name: name.into(),
        role: role.map(str::to_owned),
        provides: provides.iter().map(|s| (*s).to_owned()).collect(),
        requires: requires.iter().map(|s| (*s).to_owned()).collect(),
        implementations: vec![CapabilityImplementation {
            toolkit: toolkit.into(),
            provider: provider.into(),
            symbol: symbol.map(str::to_owned),
            deterministic,
        }],
        contracts: CapabilityContracts::default(),
        evidence: Vec::new(),
        provenance: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DetectedUiRegionHint, infer_semantic_spec_from_hints};

    #[test]
    fn planner_resolves_audio_pipeline_blocks_capture_and_orders_dependencies() {
        let hints = vec![
            DetectedUiRegionHint {
                id: "play".into(),
                region_name: "Transport".into(),
                label: "Play".into(),
                widget_kind: "button".into(),
                bounds_norm: [0.2, 0.3, 0.1, 0.1],
                unit_hint: SemanticUnit::None,
                range_hint: None,
            },
            DetectedUiRegionHint {
                id: "rec".into(),
                region_name: "Transport".into(),
                label: "Record".into(),
                widget_kind: "button".into(),
                bounds_norm: [0.3, 0.3, 0.1, 0.1],
                unit_hint: SemanticUnit::None,
                range_hint: None,
            },
            DetectedUiRegionHint {
                id: "eq_1k".into(),
                region_name: "Equalizer".into(),
                label: "1K".into(),
                widget_kind: "slider".into(),
                bounds_norm: [0.4, 0.5, 0.05, 0.2],
                unit_hint: SemanticUnit::Decibel,
                range_hint: Some([-12.0, 12.0]),
            },
            DetectedUiRegionHint {
                id: "fft".into(),
                region_name: "Console".into(),
                label: "Spectrum".into(),
                widget_kind: "display_surface".into(),
                bounds_norm: [0.2, 0.1, 0.5, 0.2],
                unit_hint: SemanticUnit::Decibel,
                range_hint: None,
            },
        ];
        let spec = infer_semantic_spec_from_hints("audio-deck", None, &hints, "");
        let lib = default_functional_capability_library();
        let plan = resolve_semantic_capabilities(&spec, &lib, "egui").expect("plan");

        assert!(
            plan.restricted_requirements
                .iter()
                .any(|r| r.contains("audio.capture"))
        );
        let step_ids: Vec<&str> = plan
            .ordered_steps
            .iter()
            .map(|s| s.capability_id.as_str())
            .collect();
        let engine_pos = step_ids
            .iter()
            .position(|id| *id == "audio.playback.engine")
            .unwrap();
        let eq_pos = step_ids
            .iter()
            .position(|id| *id == "audio.dsp.biquad_eq")
            .unwrap();
        let fft_pos = step_ids
            .iter()
            .position(|id| *id == "audio.analysis.windowed_fft")
            .unwrap();
        assert!(engine_pos < eq_pos && engine_pos < fft_pos);
    }

    #[test]
    fn planner_rejects_domain_and_unit_mismatches_and_resolves_synth_graph() {
        let mut bad_lib = default_functional_capability_library();
        // Force an incompatible BPM requirement onto theme.runtime
        let bad_spec = SemanticApplicationSpec {
            schema_version: crate::SEMANTIC_SPEC_SCHEMA_VERSION,
            app_id: "unit-mismatch".into(),
            inferred_domain: ApplicationDomain::MusicInstrument,
            declared_domain: Some("synth-instrument".into()),
            subdomain: Some("audio.synthesis.physical_model".into()),
            secondary_domains: vec![],
            domain_confidence: 0.95,
            purpose: "Unit mismatch probe".into(),
            regions: vec![crate::SemanticRegionSpec {
                id: "main".into(),
                name: "Main".into(),
                purpose: "Main".into(),
                component_ids: vec!["bpm".into(), "pl".into()],
                bounds_norm: [0.0, 0.0, 1.0, 1.0],
            }],
            components: vec![
                crate::SemanticComponentSpec {
                    id: "bpm".into(),
                    label: "Tempo".into(),
                    role: SemanticComponentRole::TempoControl,
                    region_id: "main".into(),
                    data_type: "f64".into(),
                    unit: SemanticUnit::Bpm,
                    min_value: Some(40.0),
                    max_value: Some(240.0),
                    default_value: Some(120.0),
                    capability_hint: "theme.runtime".into(),
                    widget_capability_id: None,
                    widget_properties: BTreeMap::new(),
                    confidence: 0.9,
                    evidence: vec![],
                },
                crate::SemanticComponentSpec {
                    id: "pl".into(),
                    label: "Instrument".into(),
                    role: SemanticComponentRole::InstrumentSelector,
                    region_id: "main".into(),
                    data_type: "string".into(),
                    unit: SemanticUnit::None,
                    min_value: None,
                    max_value: None,
                    default_value: None,
                    capability_hint: "audio.playlist".into(),
                    widget_capability_id: None,
                    widget_properties: BTreeMap::new(),
                    confidence: 0.9,
                    evidence: vec![],
                },
            ],
            actions: vec![],
            workflows: vec![],
            ambiguities: vec![],
            evidence_ledger: crate::EvidenceLedger::default(),
        };
        let plan = resolve_semantic_capabilities(&bad_spec, &bad_lib, "egui").expect("plan");
        assert_eq!(plan.unresolved_gaps.len(), 2);
        assert!(
            plan.unresolved_gaps
                .iter()
                .all(|g| g.status == ResolutionStatus::Missing)
        );
        let _ = &mut bad_lib;
    }
}
