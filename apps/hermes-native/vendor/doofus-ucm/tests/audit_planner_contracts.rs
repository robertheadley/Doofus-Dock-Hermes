use doofus_ucm::*;

fn component(
    id: &str,
    role: SemanticComponentRole,
    tag: &str,
    unit: SemanticUnit,
) -> SemanticComponentSpec {
    SemanticComponentSpec {
        id: id.into(),
        label: id.into(),
        role,
        region_id: "main".into(),
        data_type: "scalar".into(),
        unit,
        min_value: None,
        max_value: None,
        default_value: None,
        capability_hint: tag.into(),
        widget_capability_id: None,
        widget_properties: Default::default(),
        confidence: 0.9,
        evidence: vec![],
    }
}

fn spec(components: Vec<SemanticComponentSpec>) -> SemanticApplicationSpec {
    SemanticApplicationSpec {
        schema_version: SEMANTIC_SPEC_SCHEMA_VERSION,
        app_id: "audit".into(),
        inferred_domain: ApplicationDomain::Audio,
        declared_domain: None,
        subdomain: None,
        secondary_domains: vec![],
        domain_confidence: 0.9,
        purpose: "Contract test".into(),
        regions: vec![SemanticRegionSpec {
            id: "main".into(),
            name: "main".into(),
            purpose: "test".into(),
            component_ids: components.iter().map(|c| c.id.clone()).collect(),
            bounds_norm: [0.0, 0.0, 1.0, 1.0],
        }],
        components,
        actions: vec![],
        workflows: vec![],
        ambiguities: vec![],
        evidence_ledger: EvidenceLedger::default(),
    }
}

#[test]
fn repeated_tags_preserve_sensitivity_units_and_order() {
    let mut input = spec(vec![
        component(
            "play",
            SemanticComponentRole::TransportPlay,
            "audio.playback",
            SemanticUnit::None,
        ),
        component(
            "record",
            SemanticComponentRole::TransportRecord,
            "audio.playback",
            SemanticUnit::None,
        ),
        component(
            "db",
            SemanticComponentRole::LevelMeter,
            "audio.dsp",
            SemanticUnit::Decibel,
        ),
        component(
            "bpm",
            SemanticComponentRole::TempoControl,
            "audio.dsp",
            SemanticUnit::Bpm,
        ),
    ]);
    let library = default_functional_capability_library();
    let ids = functional_requirement_ids(&input);
    let first = resolve_semantic_capabilities(&input, &library, "egui").unwrap();
    let status = |id: &str| {
        first
            .resolutions
            .iter()
            .find(|r| r.requirement_id == ids[id])
            .unwrap()
            .status
    };
    assert_eq!(status("play"), ResolutionStatus::ExactMatch);
    assert_eq!(status("record"), ResolutionStatus::Restricted);
    assert!(matches!(
        status("db"),
        ResolutionStatus::ExactMatch | ResolutionStatus::Composed
    ));
    assert_eq!(status("bpm"), ResolutionStatus::Missing);
    input.components.reverse();
    assert_eq!(
        first,
        resolve_semantic_capabilities(&input, &library, "egui").unwrap()
    );
    assert_eq!(ids, functional_requirement_ids(&input));
}

#[test]
fn dependencies_must_have_target_implementations() {
    let input = spec(vec![component(
        "fft",
        SemanticComponentRole::SpectrumDisplay,
        "audio.fft",
        SemanticUnit::None,
    )]);
    let mut library = default_functional_capability_library();
    library
        .capabilities
        .get_mut("audio.playback.engine")
        .unwrap()
        .implementations[0]
        .toolkit = "other".into();
    let plan = resolve_semantic_capabilities(&input, &library, "egui").unwrap();
    assert_eq!(
        plan.resolutions[0].status,
        ResolutionStatus::AdapterRequired
    );
    assert!(plan.ordered_steps.is_empty());
    assert!(
        plan.resolutions[0]
            .rationale
            .contains("audio.playback.engine")
    );
}

#[test]
fn missing_dependencies_are_not_executable() {
    let input = spec(vec![component(
        "fft",
        SemanticComponentRole::SpectrumDisplay,
        "audio.fft",
        SemanticUnit::None,
    )]);
    let mut library = default_functional_capability_library();
    library
        .capabilities
        .get_mut("audio.analysis.windowed_fft")
        .unwrap()
        .requires
        .push("missing.capability".into());
    let plan = resolve_semantic_capabilities(&input, &library, "egui").unwrap();
    assert_eq!(plan.resolutions[0].status, ResolutionStatus::Missing);
    assert!(plan.ordered_steps.is_empty());
}

#[test]
fn benign_roles_cannot_select_restricted_providers_or_dependencies() {
    let library = default_functional_capability_library();
    let input = spec(vec![component(
        "capture",
        SemanticComponentRole::TransportPlay,
        "audio.capture",
        SemanticUnit::None,
    )]);
    let plan = resolve_semantic_capabilities(&input, &library, "egui").unwrap();
    assert_eq!(plan.resolutions[0].status, ResolutionStatus::Restricted);
    assert!(plan.ordered_steps.is_empty());

    let mut library = default_functional_capability_library();
    library
        .capabilities
        .get_mut("audio.analysis.windowed_fft")
        .unwrap()
        .requires
        .push("audio.input.capture".into());
    let input = spec(vec![component(
        "fft",
        SemanticComponentRole::SpectrumDisplay,
        "audio.fft",
        SemanticUnit::None,
    )]);
    let plan = resolve_semantic_capabilities(&input, &library, "egui").unwrap();
    assert_eq!(plan.resolutions[0].status, ResolutionStatus::Restricted);
    assert!(plan.ordered_steps.is_empty());
}

#[test]
fn nondeterministic_target_is_not_executable() {
    let mut library = default_functional_capability_library();
    library
        .capabilities
        .get_mut("audio.playback.engine")
        .unwrap()
        .implementations[0]
        .deterministic = false;
    let input = spec(vec![component(
        "play",
        SemanticComponentRole::TransportPlay,
        "audio.playback",
        SemanticUnit::None,
    )]);
    let plan = resolve_semantic_capabilities(&input, &library, "egui").unwrap();
    assert_eq!(plan.resolutions[0].status, ResolutionStatus::Missing);
    assert!(plan.ordered_steps.is_empty());
}

#[test]
fn nondeterministic_dependencies_are_not_executable() {
    let mut library = default_functional_capability_library();
    library
        .capabilities
        .get_mut("audio.playback.engine")
        .unwrap()
        .implementations[0]
        .deterministic = false;
    let input = spec(vec![component(
        "fft",
        SemanticComponentRole::SpectrumDisplay,
        "audio.fft",
        SemanticUnit::None,
    )]);
    let plan = resolve_semantic_capabilities(&input, &library, "egui").unwrap();
    assert_eq!(plan.resolutions[0].status, ResolutionStatus::Missing);
    assert!(plan.ordered_steps.is_empty());
}

#[test]
fn compiled_registration_rejects_missing_and_conflicting_dependencies() {
    let mut library = default_functional_capability_library();
    let deps = vec!["audio.playback.engine".to_string()];
    let id = register_compiled_application_capabilities(
        &mut library,
        "audit",
        "Audit",
        ApplicationDomain::Audio,
        &deps,
    )
    .unwrap();
    assert_eq!(
        id,
        register_compiled_application_capabilities(
            &mut library,
            "audit",
            "Audit",
            ApplicationDomain::Audio,
            &deps,
        )
        .unwrap()
    );
    assert!(
        register_compiled_application_capabilities(
            &mut library,
            "audit",
            "Audit",
            ApplicationDomain::Audio,
            &["missing".into()],
        )
        .is_err()
    );
    assert!(
        register_compiled_application_capabilities(
            &mut library,
            "audit",
            "Audit",
            ApplicationDomain::Audio,
            &[],
        )
        .is_err()
    );
}

#[test]
fn target_toolkit_is_trimmed_and_duplicate_components_are_rejected() {
    let mut input = spec(vec![component(
        "play",
        SemanticComponentRole::TransportPlay,
        "audio.playback",
        SemanticUnit::None,
    )]);
    let library = default_functional_capability_library();
    assert_eq!(
        resolve_semantic_capabilities(&input, &library, "egui").unwrap(),
        resolve_semantic_capabilities(&input, &library, " egui ").unwrap()
    );
    input.components.push(input.components[0].clone());
    assert!(resolve_semantic_capabilities(&input, &library, "egui").is_err());
}

#[test]
fn incompatible_domain_does_not_report_an_adapter_requirement() {
    let input = spec(vec![component(
        "play",
        SemanticComponentRole::TransportPlay,
        "audio.playback",
        SemanticUnit::None,
    )]);
    let mut library = default_functional_capability_library();
    let cap = library
        .capabilities
        .get_mut("audio.playback.engine")
        .unwrap();
    cap.implementations[0].toolkit = "other".into();
    cap.contracts.rejected_domains.push("audio".into());
    let plan = resolve_semantic_capabilities(&input, &library, "egui").unwrap();
    assert_eq!(plan.resolutions[0].status, ResolutionStatus::Missing);
}
