//! Domain-independent Semantic Compilation schemas, pattern catalog, and
//! deterministic UI/domain semantic inference (P13-01..P13-10).
//!
//! All inferred semantics remain explicitly quarantined (`EvidenceStatus::Inferred`
//! or `EvidenceStatus::Recognized`) and separate from permission grants (A08).

use crate::{
    CapabilityDomain, CapabilityKind, CapabilityLibrary, EvidenceClaim, EvidenceLedger,
    EvidenceRecord, EvidenceSourceKind, EvidenceStatus,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const SEMANTIC_SPEC_SCHEMA_VERSION: u32 = 1;

/// High-level functional application domain inferred from interface structure.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ApplicationDomain {
    Audio,
    Image,
    FileManagement,
    Dashboard,
    CodeEditor,
    #[default]
    Utility,
    Mixed,
}

/// Functional semantic role assigned to an interactive or display control.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum SemanticComponentRole {
    TransportPlay,
    TransportPause,
    TransportStop,
    TransportPrev,
    TransportNext,
    TransportRecord,
    TransportLoop,
    TransportShuffle,
    SeekSlider,
    GainControl,
    MuteToggle,
    EqBandSlider,
    SpectrumDisplay,
    LevelMeter,
    PlaylistView,
    ThemeSelector,
    AccentPicker,
    IntensitySlider,
    OptionCheckbox,
    OptionRadio,
    ModeSelector,
    NavigationTree,
    StatusReadout,
    TelemetryMeter,
    #[default]
    GenericAction,
    GenericDisplay,
    GenericInput,
}

impl SemanticComponentRole {
    pub fn canonical_capability_tag(self) -> &'static str {
        match self {
            Self::TransportPlay
            | Self::TransportPause
            | Self::TransportStop
            | Self::TransportPrev
            | Self::TransportNext
            | Self::TransportLoop
            | Self::TransportShuffle
            | Self::SeekSlider => "audio.playback",
            Self::TransportRecord => "audio.capture",
            Self::GainControl | Self::MuteToggle | Self::EqBandSlider => "audio.dsp",
            Self::SpectrumDisplay | Self::LevelMeter => "audio.fft",
            Self::PlaylistView => "audio.playlist",
            Self::ThemeSelector | Self::AccentPicker | Self::IntensitySlider => "theme.runtime",
            Self::NavigationTree => "files.explorer",
            Self::TelemetryMeter | Self::StatusReadout => "telemetry.host",
            Self::GenericDisplay => "view.display",
            Self::GenericInput => "data.input",
            Self::OptionCheckbox | Self::OptionRadio | Self::ModeSelector | Self::GenericAction => {
                "app.control"
            }
        }
    }

    pub fn inferred_sensitivity(self) -> SensitivityClass {
        match self {
            Self::TransportRecord => SensitivityClass::HardwareCapture,
            _ => SensitivityClass::Benign,
        }
    }
}

/// Interaction modality induced by a semantic component.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum ActionKind {
    #[default]
    Trigger,
    ValueChange,
    Selection,
    StateMutation,
    SensitiveOperation,
}

/// Authorization risk tier (strictly decoupled from semantic recognition).
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum SensitivityClass {
    #[default]
    Benign,
    LocalRead,
    LocalWrite,
    HardwareCapture,
    Destructive,
    Network,
}

/// Physical or UI measurement unit enforced statically and at runtime.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum SemanticUnit {
    #[default]
    None,
    Decibel,
    Hertz,
    Seconds,
    Milliseconds,
    Percent,
    Pixels,
    Degrees,
    Ratio,
}

impl SemanticUnit {
    pub fn is_compatible_with(self, other: Self) -> bool {
        self == other || self == Self::None || other == Self::None
    }
}

/// Functional control or viewport region identified in the semantic model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SemanticComponentSpec {
    pub id: String,
    pub label: String,
    pub role: SemanticComponentRole,
    pub region_id: String,
    pub data_type: String,
    #[serde(default)]
    pub unit: SemanticUnit,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min_value: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_value: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_value: Option<f64>,
    #[serde(default)]
    pub capability_hint: String,
    /// Optional canonical UCM widget capability resolved from a source-format
    /// adapter. Kept separate from `capability_hint`, which selects functional
    /// behavior and may refer to an algorithm/service rather than a widget.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub widget_capability_id: Option<String>,
    /// Source properties lowered and validated against the referenced widget
    /// contract. Screenshot source fields not represented here remain intact
    /// in the embedded source IR.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub widget_properties: BTreeMap<String, serde_json::Value>,
    pub confidence: f64,
    #[serde(default)]
    pub evidence: Vec<EvidenceClaim>,
}

/// Semantic user/system action emitted by a component.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SemanticActionSpec {
    pub id: String,
    pub source_component_id: String,
    pub kind: ActionKind,
    #[serde(default)]
    pub sensitivity: SensitivityClass,
    pub target_capability_tag: String,
    #[serde(default)]
    pub description: String,
}

/// Logical grouping of related semantic controls into one application module.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SemanticRegionSpec {
    pub id: String,
    pub name: String,
    pub purpose: String,
    #[serde(default)]
    pub component_ids: Vec<String>,
    pub bounds_norm: [f64; 4],
}

/// Multi-step user workflow spanning regions and controls.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SemanticWorkflowSpec {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub steps: Vec<String>,
    #[serde(default)]
    pub involved_regions: Vec<String>,
}

/// Explicit ambiguity / low-confidence marker preserving alternative readings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SemanticAmbiguityMarker {
    pub subject_id: String,
    pub reason: String,
    #[serde(default)]
    pub alternatives: Vec<String>,
    pub unresolved: bool,
}

/// Authoritative semantic specification bridging visual UI into executable behavior.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SemanticApplicationSpec {
    pub schema_version: u32,
    pub app_id: String,
    pub inferred_domain: ApplicationDomain,
    #[serde(default)]
    pub secondary_domains: Vec<ApplicationDomain>,
    pub domain_confidence: f64,
    pub purpose: String,
    #[serde(default)]
    pub regions: Vec<SemanticRegionSpec>,
    #[serde(default)]
    pub components: Vec<SemanticComponentSpec>,
    #[serde(default)]
    pub actions: Vec<SemanticActionSpec>,
    #[serde(default)]
    pub workflows: Vec<SemanticWorkflowSpec>,
    #[serde(default)]
    pub ambiguities: Vec<SemanticAmbiguityMarker>,
    #[serde(default)]
    pub evidence_ledger: EvidenceLedger,
}

impl SemanticApplicationSpec {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != SEMANTIC_SPEC_SCHEMA_VERSION {
            return Err(format!(
                "Unsupported SemanticApplicationSpec schema_version {}; expected {SEMANTIC_SPEC_SCHEMA_VERSION}.",
                self.schema_version
            ));
        }
        if self.app_id.trim().is_empty() || self.purpose.trim().is_empty() {
            return Err("SemanticApplicationSpec requires non-empty app_id and purpose.".into());
        }
        if !self.domain_confidence.is_finite() || !(0.0..=1.0).contains(&self.domain_confidence) {
            return Err("domain_confidence must be finite in 0.0..=1.0.".into());
        }

        let mut region_ids = BTreeSet::new();
        for region in &self.regions {
            if region.id.trim().is_empty() || !region_ids.insert(region.id.as_str()) {
                return Err(format!("Invalid or duplicate region id '{}'.", region.id));
            }
        }

        let mut comp_ids = BTreeSet::new();
        for comp in &self.components {
            if comp.id.trim().is_empty() || !comp_ids.insert(comp.id.as_str()) {
                return Err(format!("Invalid or duplicate component id '{}'.", comp.id));
            }
            if !region_ids.contains(comp.region_id.as_str()) {
                return Err(format!(
                    "Component '{}' references unknown region '{}'.",
                    comp.id, comp.region_id
                ));
            }
            if !comp.confidence.is_finite() || !(0.0..=1.0).contains(&comp.confidence) {
                return Err(format!("Component '{}' confidence out of range.", comp.id));
            }
            if comp.widget_properties.len() > 128
                || comp
                    .widget_properties
                    .keys()
                    .any(|key| key.trim().is_empty())
                || (!comp.widget_properties.is_empty() && comp.widget_capability_id.is_none())
                || comp.widget_properties.values().any(|value| {
                    serde_json::to_vec(value).map_or(true, |bytes| bytes.len() > 65_536)
                })
            {
                return Err(format!(
                    "Component '{}' has invalid or unbounded widget properties.",
                    comp.id
                ));
            }
            if comp.min_value.is_some_and(|min| !min.is_finite())
                || comp.max_value.is_some_and(|max| !max.is_finite())
            {
                return Err(format!(
                    "Component '{}' has a non-finite numeric bound.",
                    comp.id
                ));
            }
            if let (Some(min), Some(max)) = (comp.min_value, comp.max_value)
                && min > max
            {
                return Err(format!(
                    "Component '{}' has invalid [min, max] bounds.",
                    comp.id
                ));
            }
            if comp.data_type == "f64" {
                // Keep validation aligned with app_compiler::default_typed_value,
                // which lowers an omitted f64 default to 0.0.
                let default = comp.default_value.unwrap_or(0.0);
                if !default.is_finite() {
                    return Err(format!(
                        "Numeric component '{}' has a non-finite default value.",
                        comp.id
                    ));
                }
                if comp.min_value.is_some_and(|min| default < min)
                    || comp.max_value.is_some_and(|max| default > max)
                {
                    return Err(format!(
                        "Numeric component '{}' default value is outside its bounds.",
                        comp.id
                    ));
                }
            }
            for claim in &comp.evidence {
                claim.validate()?;
                if claim.status == EvidenceStatus::Verified {
                    return Err(format!(
                        "Inferred semantic component '{}' cannot self-attest Verified evidence.",
                        comp.id
                    ));
                }
            }
        }

        for region in &self.regions {
            for cid in &region.component_ids {
                if !comp_ids.contains(cid.as_str()) {
                    return Err(format!(
                        "Region '{}' references unknown component '{cid}'.",
                        region.id
                    ));
                }
            }
        }

        let mut action_ids = BTreeSet::new();
        for action in &self.actions {
            if action.id.trim().is_empty() || !action_ids.insert(action.id.as_str()) {
                return Err(format!("Invalid or duplicate action id '{}'.", action.id));
            }
            if !comp_ids.contains(action.source_component_id.as_str()) {
                return Err(format!(
                    "Action '{}' references unknown component '{}'.",
                    action.id, action.source_component_id
                ));
            }
        }

        for workflow in &self.workflows {
            for rid in &workflow.involved_regions {
                if !region_ids.contains(rid.as_str()) {
                    return Err(format!(
                        "Workflow '{}' references unknown region '{rid}'.",
                        workflow.id
                    ));
                }
            }
        }

        self.evidence_ledger.validate()?;
        for claim in self.evidence_ledger.claims.values() {
            if claim.status == EvidenceStatus::Verified {
                return Err(format!(
                    "Semantic evidence ledger claim '{}' must remain quarantined (never Verified by inference).",
                    claim.claim
                ));
            }
        }
        Ok(())
    }

    /// Validate visual widget references and supplied properties against the
    /// canonical UCM library. Functional `capability_hint` remains independent.
    pub fn validate_widget_bindings(&self, library: &CapabilityLibrary) -> Result<(), String> {
        self.validate()?;
        for component in &self.components {
            let Some(widget_id) = component.widget_capability_id.as_deref() else {
                continue;
            };
            let capability = library.get(widget_id).ok_or_else(|| {
                format!(
                    "Semantic component '{}' references missing widget capability '{}'.",
                    component.id, widget_id
                )
            })?;
            if capability.domain != CapabilityDomain::Ui
                || capability.kind != CapabilityKind::Component
            {
                return Err(format!(
                    "Semantic component '{}' widget capability '{}' is not a UI component.",
                    component.id, widget_id
                ));
            }
            let contract = capability.widget_contract()?.ok_or_else(|| {
                format!(
                    "Semantic component '{}' widget capability '{}' has no canonical widget contract.",
                    component.id, widget_id
                )
            })?;
            for (property_name, value) in &component.widget_properties {
                let property = contract.properties.get(property_name).ok_or_else(|| {
                    format!(
                        "Semantic component '{}' supplies undeclared widget property '{}' for '{}'.",
                        component.id, property_name, widget_id
                    )
                })?;
                property.validate_value(value).map_err(|error| {
                    format!(
                        "Semantic component '{}' widget property '{}' violates '{}': {error}",
                        component.id, property_name, widget_id
                    )
                })?;
            }
        }
        Ok(())
    }

    /// Validate that every semantic action names a registered capability ID or
    /// an exact `provides` tag in the caller's authoritative UCM library.
    /// Registration does not grant permission to execute the target.
    pub fn validate_action_targets(&self, library: &CapabilityLibrary) -> Result<(), String> {
        self.validate()?;
        for action in &self.actions {
            let target = action.target_capability_tag.as_str();
            if target.trim().is_empty() || target.trim() != target || target.len() > 128 {
                return Err(format!(
                    "Semantic action '{}' has a blank, non-canonical, or over-limit target capability (maximum 128 bytes).",
                    action.id
                ));
            }
            let registered_id = library.get(target).is_some();
            let registered_tag = library
                .capabilities
                .values()
                .any(|capability| capability.provides.iter().any(|tag| tag == target));
            if !registered_id && !registered_tag {
                return Err(format!(
                    "Semantic action '{}' targets unknown capability ID or provides tag '{}'.",
                    action.id, target
                ));
            }
        }
        Ok(())
    }

    /// Validate action sensitivity for the generic compiler's role-based
    /// permission lowering. Until action-specific permissions are lowered,
    /// action sensitivity must equal the source component's inferred tier.
    pub fn validate_generic_action_sensitivities(&self) -> Result<(), String> {
        self.validate()?;
        for action in &self.actions {
            let component = self
                .components
                .iter()
                .find(|component| component.id == action.source_component_id)
                .expect("structural validation verifies every action source");
            let role_sensitivity = component.role.inferred_sensitivity();
            if action.sensitivity != role_sensitivity {
                return Err(format!(
                    "Semantic action '{}' declares {:?} sensitivity, but generic permission lowering supports only the source component role's {:?} tier.",
                    action.id, action.sensitivity, role_sensitivity
                ));
            }
        }
        Ok(())
    }
}

/// Reusable semantic UI pattern registered independently of themes or visuals.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SemanticPattern {
    pub id: String,
    pub domain: ApplicationDomain,
    pub required_roles: Vec<SemanticComponentRole>,
    pub capability_tags: Vec<String>,
    pub description: String,
}

/// Authoritative library of reusable semantic UI/application patterns (P13-09).
pub fn default_semantic_patterns() -> Vec<SemanticPattern> {
    vec![
        SemanticPattern {
            id: "pattern.audio.transport".into(),
            domain: ApplicationDomain::Audio,
            required_roles: vec![
                SemanticComponentRole::TransportPlay,
                SemanticComponentRole::TransportPause,
                SemanticComponentRole::TransportStop,
            ],
            capability_tags: vec!["audio.playback".into()],
            description: "Media playback transport controls and time scrubber.".into(),
        },
        SemanticPattern {
            id: "pattern.audio.equalizer".into(),
            domain: ApplicationDomain::Audio,
            required_roles: vec![
                SemanticComponentRole::GainControl,
                SemanticComponentRole::EqBandSlider,
            ],
            capability_tags: vec!["audio.dsp".into()],
            description: "Multi-band parametric/graphic audio equalizer deck.".into(),
        },
        SemanticPattern {
            id: "pattern.audio.spectrum_analyzer".into(),
            domain: ApplicationDomain::Audio,
            required_roles: vec![
                SemanticComponentRole::SpectrumDisplay,
                SemanticComponentRole::LevelMeter,
            ],
            capability_tags: vec!["audio.fft".into()],
            description: "Real-time windowed FFT spectrum and dB peak meter.".into(),
        },
        SemanticPattern {
            id: "pattern.audio.playlist".into(),
            domain: ApplicationDomain::Audio,
            required_roles: vec![SemanticComponentRole::PlaylistView],
            capability_tags: vec!["audio.playlist".into()],
            description: "Ordered track queue with active selection and playback trigger.".into(),
        },
        SemanticPattern {
            id: "pattern.ui.appearance_controls".into(),
            domain: ApplicationDomain::Utility,
            required_roles: vec![
                SemanticComponentRole::ThemeSelector,
                SemanticComponentRole::AccentPicker,
            ],
            capability_tags: vec!["theme.runtime".into()],
            description: "Live theme variant selector and accent customization controls.".into(),
        },
        SemanticPattern {
            id: "pattern.telemetry.system_metrics".into(),
            domain: ApplicationDomain::Dashboard,
            required_roles: vec![
                SemanticComponentRole::TelemetryMeter,
                SemanticComponentRole::StatusReadout,
            ],
            capability_tags: vec!["telemetry.host".into()],
            description: "Host process CPU/memory telemetry readout and status bar.".into(),
        },
        SemanticPattern {
            id: "pattern.files.explorer".into(),
            domain: ApplicationDomain::FileManagement,
            required_roles: vec![SemanticComponentRole::NavigationTree],
            capability_tags: vec!["files.explorer".into()],
            description: "Hierarchical workspace and filesystem tree browser.".into(),
        },
        SemanticPattern {
            id: "pattern.image.inspector".into(),
            domain: ApplicationDomain::Image,
            required_roles: vec![
                SemanticComponentRole::GenericDisplay,
                SemanticComponentRole::IntensitySlider,
            ],
            capability_tags: vec!["image.viewer".into()],
            description: "Image viewport canvas with zoom/contrast inspection controls.".into(),
        },
        SemanticPattern {
            id: "pattern.editor.code_workspace".into(),
            domain: ApplicationDomain::CodeEditor,
            required_roles: vec![
                SemanticComponentRole::NavigationTree,
                SemanticComponentRole::GenericInput,
            ],
            capability_tags: vec!["document.editor".into()],
            description: "Structured document editor with navigation tree and inspector.".into(),
        },
        SemanticPattern {
            id: "pattern.dashboard.kpi_grid".into(),
            domain: ApplicationDomain::Dashboard,
            required_roles: vec![
                SemanticComponentRole::TelemetryMeter,
                SemanticComponentRole::ModeSelector,
            ],
            capability_tags: vec!["dashboard.metrics".into()],
            description: "Operational dashboard combining live metric cards and mode filters."
                .into(),
        },
    ]
}

/// Input observation emitted by visual decomposition or declarative UI inspection.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DetectedUiRegionHint {
    pub id: String,
    pub region_name: String,
    pub label: String,
    pub widget_kind: String,
    #[serde(default)]
    pub bounds_norm: [f64; 4],
    #[serde(default)]
    pub unit_hint: SemanticUnit,
    #[serde(default)]
    pub range_hint: Option<[f64; 2]>,
}

/// Deterministically infer a validated `SemanticApplicationSpec` from detected UI regions.
pub fn infer_semantic_spec_from_hints(
    app_id: &str,
    purpose_hint: Option<&str>,
    hints: &[DetectedUiRegionHint],
    source_sha256: &str,
) -> SemanticApplicationSpec {
    let mut regions_map: BTreeMap<String, SemanticRegionSpec> = BTreeMap::new();
    let mut components = Vec::with_capacity(hints.len());
    let mut actions = Vec::new();
    let mut ambiguities = Vec::new();
    let mut ledger = EvidenceLedger::default();
    let mut domain_votes: BTreeMap<ApplicationDomain, usize> = BTreeMap::new();

    for (idx, hint) in hints.iter().enumerate() {
        let lower = format!("{} {} {}", hint.label, hint.widget_kind, hint.region_name)
            .to_ascii_lowercase();
        let (role, data_type, unit, action_kind, domain_vote, conf, ambiguous_alts) =
            classify_hint(&lower, &hint.widget_kind, hint.unit_hint);
        *domain_votes.entry(domain_vote).or_insert(0) += 1;

        let region_key = sanitize_id(&hint.region_name);
        regions_map
            .entry(region_key.clone())
            .and_modify(|reg| {
                reg.component_ids.push(hint.id.clone());
            })
            .or_insert_with(|| SemanticRegionSpec {
                id: region_key.clone(),
                name: hint.region_name.clone(),
                purpose: format!("Controls and views for {}", hint.region_name),
                component_ids: vec![hint.id.clone()],
                bounds_norm: hint.bounds_norm,
            });

        let claim = EvidenceClaim {
            claim: format!("semantic.component.{}", hint.id),
            status: EvidenceStatus::Inferred,
            confidence: Some(conf),
            evidence: vec![EvidenceRecord {
                kind: EvidenceSourceKind::StaticAnalyzer,
                asset_digest: (!source_sha256.is_empty()).then(|| source_sha256.to_owned()),
                bounds: Some(hint.bounds_norm),
                detector: Some("doofus-ucm::semantics".into()),
                detector_version: Some(env!("CARGO_PKG_VERSION").into()),
                license: Some("MIT".into()),
                detail: format!(
                    "label='{}' kind='{}' -> {role:?}",
                    hint.label, hint.widget_kind
                ),
            }],
        };
        let _ = ledger.record(claim.clone());

        let (min_val, max_val, def_val) = match hint.range_hint {
            Some([lo, hi]) if lo.is_finite() && hi.is_finite() && lo <= hi => {
                (Some(lo), Some(hi), Some((lo + hi) * 0.5))
            }
            _ => default_bounds_for_role(role),
        };
        let cap_tag = role.canonical_capability_tag().to_owned();

        components.push(SemanticComponentSpec {
            id: hint.id.clone(),
            label: hint.label.clone(),
            role,
            region_id: region_key.clone(),
            data_type: data_type.to_owned(),
            unit,
            min_value: min_val,
            max_value: max_val,
            default_value: def_val,
            capability_hint: cap_tag.clone(),
            widget_capability_id: None,
            widget_properties: BTreeMap::new(),
            confidence: conf,
            evidence: vec![claim],
        });

        let sensitivity = role.inferred_sensitivity();
        let eff_kind = if sensitivity != SensitivityClass::Benign {
            ActionKind::SensitiveOperation
        } else {
            action_kind
        };
        if !matches!(
            role,
            SemanticComponentRole::SpectrumDisplay
                | SemanticComponentRole::LevelMeter
                | SemanticComponentRole::TelemetryMeter
                | SemanticComponentRole::StatusReadout
                | SemanticComponentRole::GenericDisplay
        ) {
            actions.push(SemanticActionSpec {
                id: format!("act_{}_{idx}", sanitize_id(&hint.id)),
                source_component_id: hint.id.clone(),
                kind: eff_kind,
                sensitivity,
                target_capability_tag: cap_tag,
                description: format!("{} ({})", hint.label, hint.region_name),
            });
        }

        if let Some(alts) = ambiguous_alts {
            ambiguities.push(SemanticAmbiguityMarker {
                subject_id: hint.id.clone(),
                reason: "Generic or multi-domain control label requires capability disambiguation."
                    .into(),
                alternatives: alts,
                unresolved: true,
            });
        }
    }

    let mut ranked_domains: Vec<(ApplicationDomain, usize)> = domain_votes.into_iter().collect();
    ranked_domains.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let inferred_domain = ranked_domains
        .first()
        .map_or(ApplicationDomain::Utility, |(d, _)| *d);
    let total_votes: usize = ranked_domains.iter().map(|(_, c)| *c).sum();
    let domain_confidence = if total_votes == 0 {
        0.5
    } else {
        (ranked_domains[0].1 as f64 / total_votes as f64).clamp(0.35, 0.96)
    };
    let secondary_domains: Vec<ApplicationDomain> = ranked_domains
        .iter()
        .skip(1)
        .filter(|(d, _)| *d != inferred_domain)
        .map(|(d, _)| *d)
        .collect();

    let regions: Vec<SemanticRegionSpec> = regions_map.into_values().collect();
    let workflows = build_default_workflows(inferred_domain, &regions);
    let purpose = purpose_hint
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| {
            format!(
                "Interactive {:?} application compiled for '{}'",
                inferred_domain, app_id
            )
        });

    SemanticApplicationSpec {
        schema_version: SEMANTIC_SPEC_SCHEMA_VERSION,
        app_id: app_id.to_owned(),
        inferred_domain,
        secondary_domains,
        domain_confidence,
        purpose,
        regions,
        components,
        actions,
        workflows,
        ambiguities,
        evidence_ledger: ledger,
    }
}

/// Return default patterns whose domain, complete role set, and capability tags
/// are present in the specification. Inferred and secondary domains are both
/// eligible; results retain the deterministic catalog order.
pub fn match_semantic_patterns(spec: &SemanticApplicationSpec) -> Vec<SemanticPattern> {
    let roles: BTreeSet<SemanticComponentRole> = spec.components.iter().map(|c| c.role).collect();
    let domains: BTreeSet<ApplicationDomain> = std::iter::once(spec.inferred_domain)
        .chain(spec.secondary_domains.iter().copied())
        .collect();
    let capabilities: BTreeSet<&str> = spec
        .components
        .iter()
        .map(|component| component.capability_hint.as_str())
        .chain(
            spec.actions
                .iter()
                .map(|action| action.target_capability_tag.as_str()),
        )
        .collect();
    default_semantic_patterns()
        .into_iter()
        .filter(|pattern| {
            domains.contains(&pattern.domain)
                && pattern
                    .required_roles
                    .iter()
                    .all(|role| roles.contains(role))
                && pattern
                    .capability_tags
                    .iter()
                    .all(|tag| capabilities.contains(tag.as_str()))
        })
        .collect()
}

#[allow(clippy::type_complexity)]
fn classify_hint(
    lower: &str,
    widget_kind: &str,
    unit_hint: SemanticUnit,
) -> (
    SemanticComponentRole,
    &'static str,
    SemanticUnit,
    ActionKind,
    ApplicationDomain,
    f64,
    Option<Vec<String>>,
) {
    let has_tok = |tok: &str| {
        lower
            .split(|c: char| !c.is_ascii_alphanumeric())
            .any(|w| w == tok)
    };
    if (has_tok("play") || has_tok("playback"))
        && !lower.contains("playlist")
        && !lower.contains("display")
    {
        return (
            SemanticComponentRole::TransportPlay,
            "bool",
            SemanticUnit::None,
            ActionKind::Trigger,
            ApplicationDomain::Audio,
            0.94,
            None,
        );
    }
    if has_tok("pause") {
        return (
            SemanticComponentRole::TransportPause,
            "bool",
            SemanticUnit::None,
            ActionKind::Trigger,
            ApplicationDomain::Audio,
            0.93,
            None,
        );
    }
    if has_tok("stop") {
        return (
            SemanticComponentRole::TransportStop,
            "bool",
            SemanticUnit::None,
            ActionKind::Trigger,
            ApplicationDomain::Audio,
            0.93,
            None,
        );
    }
    if has_tok("prev") || has_tok("previous") || has_tok("rew") || has_tok("rewind") {
        return (
            SemanticComponentRole::TransportPrev,
            "bool",
            SemanticUnit::None,
            ActionKind::Trigger,
            ApplicationDomain::Audio,
            0.90,
            None,
        );
    }
    if has_tok("next") || has_tok("ff") || has_tok("forward") {
        return (
            SemanticComponentRole::TransportNext,
            "bool",
            SemanticUnit::None,
            ActionKind::Trigger,
            ApplicationDomain::Audio,
            0.90,
            None,
        );
    }
    if has_tok("record") || (has_tok("rec") && has_tok("transport")) {
        return (
            SemanticComponentRole::TransportRecord,
            "bool",
            SemanticUnit::None,
            ActionKind::SensitiveOperation,
            ApplicationDomain::Audio,
            0.90,
            None,
        );
    }
    if has_tok("loop") {
        return (
            SemanticComponentRole::TransportLoop,
            "bool",
            SemanticUnit::None,
            ActionKind::StateMutation,
            ApplicationDomain::Audio,
            0.91,
            None,
        );
    }
    if has_tok("shuffle") {
        return (
            SemanticComponentRole::TransportShuffle,
            "bool",
            SemanticUnit::None,
            ActionKind::StateMutation,
            ApplicationDomain::Audio,
            0.91,
            None,
        );
    }
    if lower.contains("seek")
        || lower.contains("scrubber")
        || (has_tok("transport") && widget_kind == "slider")
    {
        return (
            SemanticComponentRole::SeekSlider,
            "f64",
            SemanticUnit::Seconds,
            ActionKind::ValueChange,
            ApplicationDomain::Audio,
            0.90,
            None,
        );
    }
    if has_tok("mute") {
        return (
            SemanticComponentRole::MuteToggle,
            "bool",
            SemanticUnit::None,
            ActionKind::StateMutation,
            ApplicationDomain::Audio,
            0.92,
            None,
        );
    }
    if has_tok("gain") || has_tok("volume") || has_tok("vol") {
        return (
            SemanticComponentRole::GainControl,
            "f64",
            SemanticUnit::Decibel,
            ActionKind::ValueChange,
            ApplicationDomain::Audio,
            0.92,
            None,
        );
    }
    if has_tok("eq")
        || lower.contains("equalizer")
        || lower.contains("60hz")
        || lower.contains("1khz")
        || lower.contains("16k")
        || (widget_kind == "slider" && unit_hint == SemanticUnit::Decibel)
    {
        return (
            SemanticComponentRole::EqBandSlider,
            "f64",
            SemanticUnit::Decibel,
            ActionKind::ValueChange,
            ApplicationDomain::Audio,
            0.91,
            None,
        );
    }
    if has_tok("cpu")
        || has_tok("mem")
        || lower.contains("memory")
        || lower.contains("telemetry")
        || has_tok("kpi")
    {
        return (
            SemanticComponentRole::TelemetryMeter,
            "f64",
            if unit_hint == SemanticUnit::None {
                SemanticUnit::Percent
            } else {
                unit_hint
            },
            ActionKind::Trigger,
            ApplicationDomain::Dashboard,
            0.89,
            None,
        );
    }
    if lower.contains("spectrum") || has_tok("fft") || lower.contains("analyzer") {
        return (
            SemanticComponentRole::SpectrumDisplay,
            "float_series",
            SemanticUnit::Decibel,
            ActionKind::Trigger,
            ApplicationDomain::Audio,
            0.93,
            None,
        );
    }
    if lower.contains("db meter")
        || has_tok("vu")
        || (has_tok("meter") && unit_hint == SemanticUnit::Decibel)
    {
        return (
            SemanticComponentRole::LevelMeter,
            "f64",
            SemanticUnit::Decibel,
            ActionKind::Trigger,
            ApplicationDomain::Audio,
            0.90,
            None,
        );
    }
    if lower.contains("playlist") || lower.contains("track") {
        return (
            SemanticComponentRole::PlaylistView,
            "string_list",
            SemanticUnit::None,
            ActionKind::Selection,
            ApplicationDomain::Audio,
            0.92,
            None,
        );
    }
    if lower.contains("theme") {
        return (
            SemanticComponentRole::ThemeSelector,
            "string",
            SemanticUnit::None,
            ActionKind::Selection,
            ApplicationDomain::Utility,
            0.92,
            None,
        );
    }
    if lower.contains("accent") {
        return (
            SemanticComponentRole::AccentPicker,
            "string",
            SemanticUnit::None,
            ActionKind::ValueChange,
            ApplicationDomain::Utility,
            0.90,
            None,
        );
    }
    if lower.contains("intensity") || lower.contains("zoom") || lower.contains("contrast") {
        let dom = if lower.contains("zoom") || lower.contains("image") {
            ApplicationDomain::Image
        } else {
            ApplicationDomain::Utility
        };
        return (
            SemanticComponentRole::IntensitySlider,
            "f64",
            SemanticUnit::Percent,
            ActionKind::ValueChange,
            dom,
            0.88,
            None,
        );
    }
    if lower.contains("status") {
        return (
            SemanticComponentRole::StatusReadout,
            "string",
            SemanticUnit::None,
            ActionKind::Trigger,
            ApplicationDomain::Utility,
            0.88,
            None,
        );
    }
    if lower.contains("tree")
        || lower.contains("explorer")
        || lower.contains("folder")
        || lower.contains("files")
    {
        let dom = if lower.contains("code") || lower.contains("editor") {
            ApplicationDomain::CodeEditor
        } else {
            ApplicationDomain::FileManagement
        };
        return (
            SemanticComponentRole::NavigationTree,
            "string",
            SemanticUnit::None,
            ActionKind::Selection,
            dom,
            0.89,
            None,
        );
    }
    if widget_kind == "display_surface" || lower.contains("canvas") || lower.contains("preview") {
        let dom = if lower.contains("image") || lower.contains("photo") {
            ApplicationDomain::Image
        } else {
            ApplicationDomain::Mixed
        };
        return (
            SemanticComponentRole::GenericDisplay,
            "string",
            SemanticUnit::Pixels,
            ActionKind::Trigger,
            dom,
            0.82,
            None,
        );
    }
    if widget_kind == "checkbox" {
        return (
            SemanticComponentRole::OptionCheckbox,
            "bool",
            SemanticUnit::None,
            ActionKind::StateMutation,
            ApplicationDomain::Utility,
            0.86,
            None,
        );
    }
    if widget_kind == "radio" {
        return (
            SemanticComponentRole::OptionRadio,
            "string",
            SemanticUnit::None,
            ActionKind::Selection,
            ApplicationDomain::Utility,
            0.86,
            None,
        );
    }
    if widget_kind == "dropdown"
        || lower.contains("mode")
        || lower.contains("range")
        || lower.contains("smoothing")
    {
        return (
            SemanticComponentRole::ModeSelector,
            "string",
            SemanticUnit::None,
            ActionKind::Selection,
            ApplicationDomain::Utility,
            0.85,
            None,
        );
    }
    if widget_kind == "text_input" || lower.contains("editor") || lower.contains("document") {
        return (
            SemanticComponentRole::GenericInput,
            "string",
            SemanticUnit::None,
            ActionKind::ValueChange,
            ApplicationDomain::CodeEditor,
            0.82,
            None,
        );
    }
    (
        SemanticComponentRole::GenericAction,
        "bool",
        unit_hint,
        ActionKind::Trigger,
        ApplicationDomain::Utility,
        0.58,
        Some(vec![
            "ui.action.command".into(),
            "ui.navigation.select".into(),
        ]),
    )
}

fn default_bounds_for_role(role: SemanticComponentRole) -> (Option<f64>, Option<f64>, Option<f64>) {
    match role {
        SemanticComponentRole::GainControl | SemanticComponentRole::EqBandSlider => {
            (Some(-24.0), Some(12.0), Some(0.0))
        }
        SemanticComponentRole::IntensitySlider => (Some(0.0), Some(100.0), Some(75.0)),
        SemanticComponentRole::SeekSlider => (Some(0.0), Some(1.0), Some(0.0)),
        SemanticComponentRole::TelemetryMeter => (Some(0.0), Some(100.0), Some(0.0)),
        _ => (None, None, None),
    }
}

fn build_default_workflows(
    domain: ApplicationDomain,
    regions: &[SemanticRegionSpec],
) -> Vec<SemanticWorkflowSpec> {
    let involved: Vec<String> = regions.iter().map(|r| r.id.clone()).collect();
    match domain {
        ApplicationDomain::Audio => vec![SemanticWorkflowSpec {
            id: "workflow.audio_playback_and_analysis".into(),
            name: "Select track, adjust EQ/gain, inspect live spectrum".into(),
            steps: vec![
                "Select active track in playlist".into(),
                "Start playback via transport".into(),
                "Shape gain & EQ bands and monitor FFT spectrum".into(),
            ],
            involved_regions: involved,
        }],
        _ => vec![SemanticWorkflowSpec {
            id: "workflow.primary_interaction".into(),
            name: "Inspect and update primary workspace".into(),
            steps: vec![
                "Select item or mode".into(),
                "Inspect updated output".into(),
            ],
            involved_regions: involved,
        }],
    }
}

fn sanitize_id(input: &str) -> String {
    let s: String = input
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    if s.is_empty() { "item".into() } else { s }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn semantic_spec_with_action_target(target: &str) -> SemanticApplicationSpec {
        let hint = DetectedUiRegionHint {
            id: "play_btn".into(),
            region_name: "Transport".into(),
            label: "Play".into(),
            widget_kind: "button".into(),
            bounds_norm: [0.3, 0.4, 0.05, 0.05],
            unit_hint: SemanticUnit::None,
            range_hint: None,
        };
        let mut spec = infer_semantic_spec_from_hints("target-test", None, &[hint], "");
        spec.actions[0].target_capability_tag = target.into();
        spec
    }

    #[test]
    fn semantic_action_targets_accept_exact_ids_and_provides_tags_including_restricted() {
        let library = crate::default_functional_capability_library();
        for target in [
            "audio.playback.engine",
            "audio.playback",
            "audio.input.capture",
            "audio.capture",
        ] {
            semantic_spec_with_action_target(target)
                .validate_action_targets(&library)
                .unwrap_or_else(|error| panic!("registered target '{target}' rejected: {error}"));
        }
    }

    #[test]
    fn semantic_action_targets_reject_blank_untrimmed_and_unknown_values() {
        let library = crate::default_functional_capability_library();
        let over_limit = "x".repeat(129);
        for target in [
            "",
            "  ",
            " audio.playback.engine",
            "audio.playback ",
            "audio.unknown",
            over_limit.as_str(),
        ] {
            let error = semantic_spec_with_action_target(target)
                .validate_action_targets(&library)
                .expect_err("invalid action target must fail closed");
            assert!(error.contains("target"), "unexpected error: {error}");
        }
    }

    #[test]
    fn generic_action_sensitivity_must_match_source_role_permission_tier() {
        let mut elevated = semantic_spec_with_action_target("audio.playback");
        elevated.actions[0].sensitivity = SensitivityClass::Network;
        let error = elevated
            .validate_generic_action_sensitivities()
            .expect_err("generic lowering must reject elevated action sensitivity");
        assert!(error.contains("generic permission lowering"), "{error}");

        let mut downgraded = semantic_spec_with_action_target("audio.capture");
        downgraded.components[0].role = SemanticComponentRole::TransportRecord;
        downgraded.components[0].capability_hint = "audio.capture".into();
        downgraded.actions[0].sensitivity = SensitivityClass::Benign;
        let error = downgraded
            .validate_generic_action_sensitivities()
            .expect_err("generic lowering must reject sensitivity downgrade");
        assert!(error.contains("generic permission lowering"), "{error}");

        downgraded.actions[0].sensitivity = SensitivityClass::HardwareCapture;
        downgraded
            .validate_generic_action_sensitivities()
            .expect("role-aligned capture sensitivity remains valid");
    }

    fn semantic_spec_with_numeric_values(
        min_value: Option<f64>,
        max_value: Option<f64>,
        default_value: Option<f64>,
    ) -> SemanticApplicationSpec {
        let mut spec = semantic_spec_with_action_target("app.control");
        let component = &mut spec.components[0];
        component.data_type = "f64".into();
        component.min_value = min_value;
        component.max_value = max_value;
        component.default_value = default_value;
        spec
    }

    #[test]
    fn semantic_numeric_components_reject_non_finite_one_sided_bounds_and_inverted_ranges() {
        for invalid_bound in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            for (min_value, max_value) in [(Some(invalid_bound), None), (None, Some(invalid_bound))]
            {
                let error = semantic_spec_with_numeric_values(min_value, max_value, None)
                    .validate()
                    .expect_err("non-finite one-sided bound must fail validation");
                assert!(error.contains("non-finite numeric bound"), "{error}");
            }
        }

        let error = semantic_spec_with_numeric_values(Some(5.0), Some(4.0), None)
            .validate()
            .expect_err("inverted numeric range must fail validation");
        assert!(error.contains("invalid [min, max] bounds"), "{error}");
    }

    #[test]
    fn semantic_numeric_components_require_finite_defaults_within_supplied_bounds() {
        for invalid_default in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let error = semantic_spec_with_numeric_values(None, None, Some(invalid_default))
                .validate()
                .expect_err("non-finite numeric default must fail validation");
            assert!(error.contains("non-finite default value"), "{error}");
        }

        for (min_value, max_value, default_value) in
            [(Some(1.0), None, 0.0), (None, Some(1.0), 2.0)]
        {
            let error =
                semantic_spec_with_numeric_values(min_value, max_value, Some(default_value))
                    .validate()
                    .expect_err("numeric default outside a one-sided bound must fail validation");
            assert!(error.contains("outside its bounds"), "{error}");
        }

        for (min_value, max_value) in [(Some(1.0), None), (None, Some(-1.0))] {
            let error = semantic_spec_with_numeric_values(min_value, max_value, None)
                .validate()
                .expect_err("compiler default 0.0 outside a one-sided bound must fail");
            assert!(error.contains("outside its bounds"), "{error}");
        }

        let mut non_numeric = semantic_spec_with_numeric_values(None, None, Some(f64::NAN));
        non_numeric.components[0].data_type = "string".into();
        non_numeric
            .validate()
            .expect("f64 default restrictions must not apply to non-f64 components");
    }

    #[test]
    fn semantic_inference_classifies_audio_and_quarantines_evidence() {
        let hints = vec![
            DetectedUiRegionHint {
                id: "play_btn".into(),
                region_name: "Transport".into(),
                label: "Play".into(),
                widget_kind: "button".into(),
                bounds_norm: [0.3, 0.4, 0.05, 0.05],
                unit_hint: SemanticUnit::None,
                range_hint: None,
            },
            DetectedUiRegionHint {
                id: "rec_btn".into(),
                region_name: "Transport".into(),
                label: "Record".into(),
                widget_kind: "button".into(),
                bounds_norm: [0.4, 0.4, 0.05, 0.05],
                unit_hint: SemanticUnit::None,
                range_hint: None,
            },
            DetectedUiRegionHint {
                id: "eq_60".into(),
                region_name: "Equalizer".into(),
                label: "60Hz".into(),
                widget_kind: "slider".into(),
                bounds_norm: [0.4, 0.6, 0.04, 0.2],
                unit_hint: SemanticUnit::Decibel,
                range_hint: Some([-12.0, 12.0]),
            },
            DetectedUiRegionHint {
                id: "main_spec".into(),
                region_name: "Console".into(),
                label: "Main Output Spectrum".into(),
                widget_kind: "display_surface".into(),
                bounds_norm: [0.2, 0.2, 0.5, 0.2],
                unit_hint: SemanticUnit::Decibel,
                range_hint: None,
            },
        ];

        let spec =
            infer_semantic_spec_from_hints("copper-deck", None, &hints, "a".repeat(64).as_str());
        assert_eq!(spec.inferred_domain, ApplicationDomain::Audio);
        spec.validate().expect("valid quarantined semantic spec");
        assert!(
            spec.actions
                .iter()
                .any(|a| a.source_component_id == "rec_btn"
                    && a.sensitivity == SensitivityClass::HardwareCapture)
        );
        assert!(
            spec.evidence_ledger
                .claims
                .values()
                .all(|c| c.status == EvidenceStatus::Inferred)
        );
    }

    fn transport_pattern_spec(labels: &[&str]) -> SemanticApplicationSpec {
        let hints: Vec<_> = labels
            .iter()
            .enumerate()
            .map(|(index, label)| DetectedUiRegionHint {
                id: format!("transport-{index}"),
                region_name: "Transport".into(),
                label: (*label).into(),
                widget_kind: "button".into(),
                bounds_norm: [0.1 + index as f64 * 0.1, 0.4, 0.05, 0.05],
                unit_hint: SemanticUnit::None,
                range_hint: None,
            })
            .collect();
        infer_semantic_spec_from_hints("pattern-test", None, &hints, "")
    }

    #[test]
    fn semantic_patterns_require_every_role_and_capability_and_keep_catalog_order() {
        let partial = transport_pattern_spec(&["Play"]);
        assert!(
            match_semantic_patterns(&partial)
                .iter()
                .all(|pattern| pattern.id != "pattern.audio.transport")
        );

        let complete = transport_pattern_spec(&["Play", "Pause", "Stop"]);
        let first = match_semantic_patterns(&complete);
        let second = match_semantic_patterns(&complete);
        assert_eq!(first, second);
        assert!(first.iter().any(|pattern| {
            pattern.id == "pattern.audio.transport"
                && pattern.required_roles.len() == 3
                && pattern.capability_tags.len() == 1
                && pattern.capability_tags[0] == "audio.playback"
        }));
    }

    #[test]
    fn semantic_patterns_respect_inferred_and_secondary_domains() {
        let mut spec = transport_pattern_spec(&["Play", "Pause", "Stop"]);
        spec.inferred_domain = ApplicationDomain::Image;
        spec.secondary_domains.clear();
        assert!(
            match_semantic_patterns(&spec)
                .iter()
                .all(|pattern| pattern.domain != ApplicationDomain::Audio)
        );

        spec.secondary_domains.push(ApplicationDomain::Audio);
        assert!(
            match_semantic_patterns(&spec)
                .iter()
                .any(|pattern| pattern.id == "pattern.audio.transport")
        );
    }

    #[test]
    fn semantic_patterns_reject_missing_capability_tags_even_when_roles_match() {
        let mut spec = transport_pattern_spec(&["Play", "Pause", "Stop"]);
        for component in &mut spec.components {
            component.capability_hint = "unrelated.capability".into();
        }
        for action in &mut spec.actions {
            action.target_capability_tag = "unrelated.capability".into();
        }
        assert!(
            match_semantic_patterns(&spec)
                .iter()
                .all(|pattern| pattern.id != "pattern.audio.transport")
        );
    }

    #[test]
    fn semantic_widget_capability_reference_is_optional_in_legacy_json() {
        let hint = DetectedUiRegionHint {
            id: "play_btn".into(),
            region_name: "Transport".into(),
            label: "Play".into(),
            widget_kind: "button".into(),
            bounds_norm: [0.3, 0.4, 0.05, 0.05],
            unit_hint: SemanticUnit::None,
            range_hint: None,
        };
        let mut value = serde_json::to_value(infer_semantic_spec_from_hints(
            "legacy-app",
            None,
            &[hint],
            "",
        ))
        .expect("serialize semantic specification");
        value["components"][0]
            .as_object_mut()
            .expect("semantic component object")
            .remove("widget_capability_id");
        value["components"][0]
            .as_object_mut()
            .expect("semantic component object")
            .remove("widget_properties");

        let restored: SemanticApplicationSpec =
            serde_json::from_value(value).expect("legacy semantic JSON without optional field");
        assert_eq!(restored.components[0].widget_capability_id, None);
    }
}
