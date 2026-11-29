use doofus_ucm::{
    CONSUMER_CONTRACT_SCHEMA_VERSION, DownstreamConsumerContract, DownstreamIntegrationRequest,
    DownstreamRequestQueue, INTEGRATION_REQUEST_SCHEMA_VERSION, ReleaseCompatibilityReceipt,
    RequestPriority, RequestScope, RequestStatus, deduplicate_request, diff_framework_manifests,
};
use doofusdock_core::export_doofusdock_framework_manifest;
use std::fs;
use std::path::Path;

#[test]
fn core_framework_manifest_projects_deterministically_from_ucm() {
    let m1 = export_doofusdock_framework_manifest("4fa1f74").unwrap();
    let m2 = export_doofusdock_framework_manifest("4fa1f74").unwrap();
    assert_eq!(m1.manifest_sha256, m2.manifest_sha256);
    assert!(m1.capabilities.contains_key("a2ui.catalog.export"));
    assert!(m1.capabilities.contains_key("a2ui.surface.adapter"));
    assert!(m1.capabilities.contains_key("ecosystem.manifest.export"));
    assert!(m1.capabilities.contains_key("ecosystem.change.diff"));
    assert!(m1.public_crates.len() >= 10);
    assert!(m1.persisted_schemas.contains_key("layout_document"));
    assert!(m1.persisted_schemas.contains_key("a2ui_surface_snapshot"));

    // Diff against identical revision yields clean empty delta.
    let diff = diff_framework_manifests(&m1, &m2, &[], None).unwrap();
    assert!(diff.added_capabilities.is_empty());
    assert!(diff.modified_capabilities.is_empty());
    assert!(diff.removed_or_deprecated_capabilities.is_empty());
    assert!(!diff.has_breaking_changes);
}

#[test]
fn committed_ecosystem_contracts_queue_and_receipt_validate_against_manifest() {
    let manifest = export_doofusdock_framework_manifest("HEAD").unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("..");
    let eco = root.join("docs").join("ecosystem");

    // 1. Validate committed manifest matches live UCM capabilities (allow git_revision lag between commits).
    let committed_raw = fs::read_to_string(eco.join("framework-capability-manifest.json")).unwrap();
    let committed_manifest =
        doofus_ucm::FrameworkCapabilityManifest::from_json(&committed_raw).unwrap();
    committed_manifest.validate().unwrap();
    assert_eq!(
        committed_manifest.capabilities.len(),
        manifest.capabilities.len()
    );
    assert_eq!(
        committed_manifest.a2ui_catalog_sha256,
        manifest.a2ui_catalog_sha256
    );

    // 2. Validate every committed downstream consumer contract.
    for name in ["doofus-dock-hermes.json", "doofusimage.json"] {
        let raw = fs::read_to_string(eco.join("consumers").join(name)).unwrap();
        let contract = DownstreamConsumerContract::from_json(&raw).unwrap();
        assert_eq!(contract.schema_version, CONSUMER_CONTRACT_SCHEMA_VERSION);
        let warnings = contract.validate(&manifest).unwrap();
        assert!(
            warnings.is_empty(),
            "{name}: unexpected warnings: {warnings:?}"
        );
    }

    // 3. Validate committed request queue and deduplication behavior.
    let queue_raw = fs::read_to_string(eco.join("requests").join("queue.json")).unwrap();
    let queue = DownstreamRequestQueue::from_json(&queue_raw).unwrap();
    queue.validate().unwrap();

    let probe = DownstreamIntegrationRequest {
        schema_version: INTEGRATION_REQUEST_SCHEMA_VERSION,
        request_id: "REQ-PROBE-01".into(),
        originating_repository: "https://github.com/robertheadley/Doofus-Dock-Hermes".into(),
        consumer_revision: "554cbb5".into(),
        framework_revision: "4fa1f74".into(),
        affected_capability: "a2ui.surface.adapter".into(),
        problem_description: "Verify request triage deduplication against committed queue".into(),
        reproduction_steps: vec!["run doofus-explorer validate-requests".into()],
        proposed_acceptance_criteria: vec!["queue validates cleanly".into()],
        priority: RequestPriority::P2,
        scope: RequestScope::GeneralFramework,
        dependencies: vec![],
        status: RequestStatus::Submitted,
        evidence: vec![],
        resolution_revision: None,
        duplicate_of: None,
    };
    let dedupe = deduplicate_request(&probe, &manifest, &queue.requests, &[]);
    assert_eq!(
        dedupe.matched_existing_capability.as_deref(),
        Some("a2ui.surface.adapter")
    );
    assert!(dedupe.scope_valid_for_framework);

    // 4. Validate committed release compatibility receipt if present.
    let receipt_path = eco.join("release-compatibility-receipt.json");
    if receipt_path.is_file() {
        let r_raw = fs::read_to_string(&receipt_path).unwrap();
        let receipt: ReleaseCompatibilityReceipt = serde_json::from_str(&r_raw).unwrap();
        receipt.validate().unwrap();
    }
}
