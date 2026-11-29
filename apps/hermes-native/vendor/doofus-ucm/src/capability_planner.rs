//! Functional capability matching, gap resolution, algorithm selection, and
//! acyclic dependency planning over `SemanticApplicationSpec` (P13-11..P13-15).

use crate::{
    CapabilityContracts, CapabilityDomain, CapabilityImplementation, CapabilityKind,
    CapabilityLibrary, CapabilitySpec, SemanticApplicationSpec, SemanticComponentRole,
    SemanticUnit, SensitivityClass, UCM_SCHEMA_VERSION,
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

/// Canonical UCM functional capability library spanning audio, telemetry, UI, files, image, editor, dashboard.
pub fn default_functional_capability_library() -> CapabilityLibrary {
    let mut lib = CapabilityLibrary::new();
    let specs = [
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
        cap(
            "audio.playlist.manager",
            CapabilityDomain::Software,
            CapabilityKind::Operation,
            "Ordered Audio Playlist Selection & Queue Manager",
            Some("playlist"),
            &["audio.playlist", "app.control"],
            &["audio.playback.engine"],
            "egui",
            "doofusdock-demo",
            Some("host::PlaylistService"),
            true,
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
        cap(
            "theme.runtime.switcher",
            CapabilityDomain::Software,
            CapabilityKind::Operation,
            "Atomic Compiled Theme Package & Accent Switcher",
            Some("appearance"),
            &["theme.runtime", "app.control"],
            &[],
            "egui",
            "doofusdock-demo",
            Some("Demo::activate_theme"),
            true,
        ),
        cap(
            "files.workspace.explorer",
            CapabilityDomain::Software,
            CapabilityKind::Provider,
            "Bounded Read-Only Workspace Directory Explorer",
            Some("explorer"),
            &["files.explorer", "app.control"],
            &[],
            "egui",
            "doofusdock-demo",
            Some("host::WorkspaceExplorer"),
            true,
        ),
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
    ];
    for spec in specs {
        let _ = lib.register(spec);
    }
    lib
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
    if lib.get(&cap_id).is_some() {
        return Ok(cap_id);
    }
    let domain_tag = serde_json::to_value(domain)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_else(|| "mixed".into());
    let requires: Vec<String> = resolved_cap_ids
        .iter()
        .filter(|id| lib.get(id).is_some())
        .cloned()
        .collect();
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

/// Match semantic requirements to registered capabilities, enforce sensitivity gates,
/// pick deterministic algorithms, and emit an acyclic topological dependency plan.
pub fn resolve_semantic_capabilities(
    spec: &SemanticApplicationSpec,
    library: &CapabilityLibrary,
    target_toolkit: &str,
) -> Result<CapabilityResolutionPlan, String> {
    spec.validate()?;

    let mut reqs = Vec::new();
    let mut seen_tags = BTreeSet::new();
    for comp in &spec.components {
        let tag = comp.capability_hint.trim();
        if tag.is_empty() || !seen_tags.insert(tag.to_owned()) {
            continue;
        }
        reqs.push(FunctionalContractRequirement {
            requirement_id: format!("req.{tag}"),
            required_tag: tag.to_owned(),
            expected_unit: comp.unit,
            streaming: matches!(
                comp.role,
                SemanticComponentRole::SpectrumDisplay
                    | SemanticComponentRole::LevelMeter
                    | SemanticComponentRole::TelemetryMeter
                    | SemanticComponentRole::SeekSlider
            ),
            deterministic: true,
            max_latency_ms: Some(16.0),
            sensitivity: comp.role.inferred_sensitivity(),
        });
    }

    let mut resolutions = Vec::with_capacity(reqs.len());
    let mut matched_cap_ids: BTreeSet<String> = BTreeSet::new();
    let mut unresolved_gaps = Vec::new();
    let mut restricted_requirements = Vec::new();

    for req in &reqs {
        if matches!(
            req.sensitivity,
            SensitivityClass::HardwareCapture | SensitivityClass::Destructive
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

        let mut candidates: Vec<(&CapabilitySpec, f64)> = library
            .capabilities
            .values()
            .filter(|c| c.provides.iter().any(|p| p == &req.required_tag))
            .map(|c| {
                let mut score = 0.60;
                if c.implementations
                    .iter()
                    .any(|i| i.toolkit == target_toolkit)
                {
                    score += 0.25;
                }
                if c.implementations.iter().any(|i| i.deterministic) {
                    score += 0.10;
                }
                if c.domain == CapabilityDomain::Algorithm
                    && req.expected_unit != SemanticUnit::None
                {
                    score += 0.05;
                }
                (c, score)
            })
            .collect();
        candidates.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.id.cmp(&b.0.id)));

        if let Some((best, score)) = candidates.first() {
            let deps = library.resolve_dependencies(&best.id)?;
            for d in &deps {
                matched_cap_ids.insert(d.clone());
            }
            let algo = select_algorithm_for(req, best);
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
                    "Matched '{}' ({}) at compatibility score {:.2}.",
                    best.id, best.name, score
                ),
                missing_tags: Vec::new(),
            });
        } else {
            let gap = CapabilityResolutionRecord {
                requirement_id: req.requirement_id.clone(),
                status: ResolutionStatus::Missing,
                matched_capability_ids: Vec::new(),
                selected_algorithm: None,
                compatibility_score: 0.0,
                rationale: format!("No registered capability provides '{}'.", req.required_tag),
                missing_tags: vec![req.required_tag.clone()],
            };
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
        deterministic: cap.implementations.iter().any(|i| i.deterministic),
        streaming_safe: true,
        rationale: format!(
            "Selected deterministic streaming algorithm '{algo_id}' for '{}'.",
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
        let implementation = spec
            .implementations
            .iter()
            .find(|i| i.toolkit == target_toolkit)
            .cloned()
            .or_else(|| spec.implementations.first().cloned());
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
}
