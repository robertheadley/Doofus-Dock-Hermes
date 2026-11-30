//! Self-contained versioned Application Package manifest, SHA-256 integrity
//! verification, ExtensionRegistry bridge (`P15-05`), and runtime/package unit tests.

use crate::{
    ApiVersion, AppStateSnapshot, ApplicationIr, CompatibilityRange, DockError, ErrorCode,
    ExtensionDescriptor, ExtensionFallbackPolicy, ExtensionRegistry, ModalityExtension,
    UrneProjection, project_application_ir_to_urne,
};
use doofus_ucm::sha256_hex;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path};
use std::sync::Arc;

pub const APPLICATION_PACKAGE_SCHEMA_VERSION: u32 = 1;

/// Authoritative manifest for a compiled DoofusDock application package directory (`P15-01`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApplicationPackageManifest {
    pub schema_version: u32,
    pub app_id: String,
    pub name: String,
    pub version: String,
    pub theme_package_path: String,
    pub application_ir_path: String,
    pub layout_ir_path: String,
    pub semantic_spec_path: String,
    pub capability_plan_path: String,
    pub provenance_path: String,
    pub urne_path: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state_snapshot_path: Option<String>,
    pub cache_fingerprint: String,
    #[serde(default)]
    pub file_digests: BTreeMap<String, String>,
    #[serde(default)]
    pub promoted_capabilities: Vec<String>,
    pub extension_id: String,
}

impl ApplicationPackageManifest {
    pub fn default_paths(
        app_id: &str,
        name: &str,
        version: &str,
        theme_package_path: &str,
        cache_fingerprint: &str,
    ) -> Self {
        let clean = sanitize_ext_token(app_id);
        Self {
            schema_version: APPLICATION_PACKAGE_SCHEMA_VERSION,
            app_id: app_id.to_owned(),
            name: name.to_owned(),
            version: version.to_owned(),
            theme_package_path: theme_package_path.to_owned(),
            application_ir_path: "compilation/application-ir.json".into(),
            layout_ir_path: "compilation/layout-ir.json".into(),
            semantic_spec_path: "compilation/semantic-spec.json".into(),
            capability_plan_path: "compilation/capability-plan.json".into(),
            provenance_path: "evidence/provenance.json".into(),
            urne_path: "compilation/app-urne.json".into(),
            state_snapshot_path: Some("state/default-snapshot.json".into()),
            cache_fingerprint: cache_fingerprint.to_owned(),
            file_digests: BTreeMap::new(),
            promoted_capabilities: Vec::new(),
            extension_id: format!("app:{clean}"),
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != APPLICATION_PACKAGE_SCHEMA_VERSION {
            return Err(format!(
                "Unsupported ApplicationPackageManifest schema_version {}; expected {APPLICATION_PACKAGE_SCHEMA_VERSION}.",
                self.schema_version
            ));
        }
        if self.app_id.trim().is_empty()
            || self.name.trim().is_empty()
            || self.theme_package_path.trim().is_empty()
        {
            return Err("ApplicationPackageManifest requires non-empty app_id, name, and theme_package_path.".into());
        }
        for rel in [
            self.application_ir_path.as_str(),
            self.layout_ir_path.as_str(),
            self.semantic_spec_path.as_str(),
            self.capability_plan_path.as_str(),
            self.provenance_path.as_str(),
            self.urne_path.as_str(),
        ] {
            ensure_safe_rel_path(rel)?;
        }
        if let Some(ref snap) = self.state_snapshot_path {
            ensure_safe_rel_path(snap)?;
        }
        for key in self.file_digests.keys() {
            ensure_safe_rel_path(key)?;
        }
        Ok(())
    }
}

/// Write a validated, SHA-256 sealed application package directory (`P15-01`, `P17-16`).
pub fn write_application_package_dir(
    dir: &Path,
    manifest: &mut ApplicationPackageManifest,
    app_ir: &ApplicationIr,
    urne: &UrneProjection,
    snapshot: Option<&AppStateSnapshot>,
) -> Result<(), String> {
    app_ir.validate()?;
    manifest.validate()?;

    fs::create_dir_all(dir.join("compilation")).map_err(|e| e.to_string())?;
    fs::create_dir_all(dir.join("evidence")).map_err(|e| e.to_string())?;
    fs::create_dir_all(dir.join("state")).map_err(|e| e.to_string())?;

    let mut digests = BTreeMap::new();
    let mut write_hashed = |rel: &str, bytes: &[u8]| -> Result<(), String> {
        ensure_safe_rel_path(rel)?;
        let dst = dir.join(rel);
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        fs::write(&dst, bytes).map_err(|e| format!("Failed writing {}: {e}", dst.display()))?;
        digests.insert(rel.to_owned(), sha256_hex(bytes));
        Ok(())
    };

    write_hashed(
        &manifest.application_ir_path,
        serde_json::to_string_pretty(app_ir)
            .map_err(|e| e.to_string())?
            .as_bytes(),
    )?;
    write_hashed(
        &manifest.layout_ir_path,
        serde_json::to_string_pretty(&app_ir.layout_ir)
            .map_err(|e| e.to_string())?
            .as_bytes(),
    )?;
    write_hashed(
        &manifest.semantic_spec_path,
        serde_json::to_string_pretty(&app_ir.semantic_spec)
            .map_err(|e| e.to_string())?
            .as_bytes(),
    )?;
    write_hashed(
        &manifest.capability_plan_path,
        serde_json::to_string_pretty(&app_ir.capability_plan)
            .map_err(|e| e.to_string())?
            .as_bytes(),
    )?;
    write_hashed(
        &manifest.provenance_path,
        serde_json::to_string_pretty(&app_ir.provenance)
            .map_err(|e| e.to_string())?
            .as_bytes(),
    )?;
    write_hashed(
        &manifest.urne_path,
        serde_json::to_string_pretty(urne)
            .map_err(|e| e.to_string())?
            .as_bytes(),
    )?;
    if let Some(ref snap_rel) = manifest.state_snapshot_path {
        let default_snap = app_ir.initial_state_snapshot();
        let snap = snapshot.unwrap_or(&default_snap);
        write_hashed(
            snap_rel,
            serde_json::to_string_pretty(snap)
                .map_err(|e| e.to_string())?
                .as_bytes(),
        )?;
    }

    manifest.file_digests = digests;
    let manifest_bytes = serde_json::to_string_pretty(manifest).map_err(|e| e.to_string())?;
    fs::write(dir.join("app-manifest.json"), manifest_bytes)
        .map_err(|e| format!("Failed writing app-manifest.json: {e}"))
}

/// Load, digest-verify, and structurally validate an application package directory (`P15-01`, `P17-16`).
pub fn load_and_validate_application_package_dir(
    dir: &Path,
) -> Result<(ApplicationPackageManifest, ApplicationIr), String> {
    let manifest_path = dir.join("app-manifest.json");
    let manifest_raw = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("Failed reading {}: {e}", manifest_path.display()))?;
    let manifest: ApplicationPackageManifest = serde_json::from_str(&manifest_raw)
        .map_err(|e| format!("Invalid app-manifest.json: {e}"))?;
    manifest.validate()?;

    if manifest.file_digests.is_empty() {
        return Err("ApplicationPackageManifest file_digests must not be empty.".into());
    }
    for (rel, expected_sha) in &manifest.file_digests {
        let path = dir.join(rel);
        let bytes = fs::read(&path)
            .map_err(|e| format!("Missing packaged artifact '{}': {e}", path.display()))?;
        let actual = sha256_hex(&bytes);
        if &actual != expected_sha {
            return Err(format!(
                "SHA-256 digest mismatch on '{rel}': expected {expected_sha}, got {actual}."
            ));
        }
    }

    let ir_raw = fs::read_to_string(dir.join(&manifest.application_ir_path))
        .map_err(|e| format!("Failed reading ApplicationIr: {e}"))?;
    let app_ir: ApplicationIr =
        serde_json::from_str(&ir_raw).map_err(|e| format!("Invalid ApplicationIr JSON: {e}"))?;
    app_ir.validate()?;

    if app_ir.app_id != manifest.app_id {
        return Err(format!(
            "Manifest app_id '{}' != ApplicationIr app_id '{}'.",
            manifest.app_id, app_ir.app_id
        ));
    }
    let _ = project_application_ir_to_urne(&app_ir).map_err(|e| e.to_string())?;
    Ok((manifest, app_ir))
}

/// Register a compiled `ApplicationIr` inside `ExtensionRegistry` as a first-class modality (`P15-05`).
pub fn register_application_extension(
    registry: &mut ExtensionRegistry,
    app_ir: &ApplicationIr,
) -> Result<String, DockError> {
    app_ir
        .validate()
        .map_err(|msg| DockError::new(ErrorCode::SchemaError, msg, app_ir.app_id.as_str()))?;
    let api = ApiVersion { major: 1, minor: 0 };
    let clean = sanitize_ext_token(&app_ir.app_id);
    let id = format!("app:{clean}");
    let caps: Vec<String> = app_ir
        .capability_plan
        .ordered_steps
        .iter()
        .map(|s| sanitize_ext_token(&s.capability_id))
        .collect();
    registry.register_modality(ModalityExtension {
        descriptor: ExtensionDescriptor {
            namespaced_id: id.clone(),
            version: api,
            api: CompatibilityRange {
                minimum: api,
                maximum: api,
            },
            on_activate: None,
            on_shutdown: None,
        },
        validate_config: Arc::new(|_| Ok(())),
        operations: vec!["compile".into(), "execute".into(), "snapshot".into()],
        capabilities: if caps.is_empty() {
            vec![format!("app_{clean}")]
        } else {
            caps
        },
        fallback: ExtensionFallbackPolicy::PreserveOpaquePayload,
        configuration_schema: serde_json::json!({ "type": "object" }),
        required_capabilities: Vec::new(),
        incompatible_capabilities: Vec::new(),
    })?;
    Ok(id)
}

fn ensure_safe_rel_path(rel: &str) -> Result<(), String> {
    if rel.trim().is_empty() || rel.contains('\\') || rel.starts_with('/') {
        return Err(format!("Unsafe or empty relative path '{rel}'."));
    }
    let p = Path::new(rel);
    if p.is_absolute() {
        return Err(format!("Absolute path not permitted: '{rel}'."));
    }
    for comp in p.components() {
        if !matches!(comp, Component::Normal(_)) {
            return Err(format!("Disallowed path component in '{rel}'."));
        }
    }
    Ok(())
}

fn sanitize_ext_token(raw: &str) -> String {
    let out: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    if out.is_empty() {
        "compiled_app".into()
    } else {
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ApplicationRuntimeCore, CommandSpec, ControlBindingSpec, DataFlowEdgeSpec,
        DataFlowNodeKind, DataFlowNodeSpec, ErrorRecoveryPolicy, EventSpec, LayoutIr,
        LayoutNodeSpec, LayoutSlotKind, PermissionManifestEntry, PermissionPolicy,
        ResponsivePolicy, RuntimeError, StateFieldSpec, StateMachineSpec, StateTransitionSpec,
        StateValue, StateValueType,
    };
    use doofus_ucm::{
        ApplicationDomain, CapabilityResolutionPlan, SemanticApplicationSpec, SemanticUnit,
        SensitivityClass,
    };

    fn sample_runtime_ir() -> ApplicationIr {
        ApplicationIr {
            schema_version: crate::APPLICATION_IR_SCHEMA_VERSION,
            app_id: "sample-audio".into(),
            name: "Sample Audio".into(),
            version: "1.0.0".into(),
            theme_id: "doofusdock-copper-deck".into(),
            layout_ir: LayoutIr {
                schema_version: 1,
                layout_id: "sample-layout".into(),
                workspace_title: "Sample".into(),
                reference_dimensions: [800, 600],
                source_sha256: String::new(),
                evidence: vec![],
                root: LayoutNodeSpec {
                    id: "main".into(),
                    kind: LayoutSlotKind::Panel,
                    orientation: None,
                    weights: vec![],
                    title: Some("Main".into()),
                    panel_id: Some("main".into()),
                    semantic_region_id: None,
                    responsive: ResponsivePolicy::default(),
                    children: vec![],
                },
            },
            semantic_spec: SemanticApplicationSpec {
                schema_version: 1,
                app_id: "sample-audio".into(),
                inferred_domain: ApplicationDomain::Audio,
                secondary_domains: vec![],
                domain_confidence: 0.92,
                purpose: "Sample runtime verification".into(),
                regions: vec![],
                components: vec![],
                actions: vec![],
                workflows: vec![],
                ambiguities: vec![],
                evidence_ledger: doofus_ucm::EvidenceLedger::default(),
            },
            capability_plan: CapabilityResolutionPlan {
                app_id: "sample-audio".into(),
                target_toolkit: "egui".into(),
                resolutions: vec![],
                ordered_steps: vec![],
                unresolved_gaps: vec![],
                restricted_requirements: vec![],
            },
            state_fields: vec![StateFieldSpec {
                id: "state.gain_db".into(),
                value_type: StateValueType::Float,
                unit: SemanticUnit::Decibel,
                default_value: StateValue::Float(0.0),
                min_value: Some(-60.0),
                max_value: Some(12.0),
                persistent: true,
                read_only: false,
            }],
            state_machines: vec![StateMachineSpec {
                id: "transport".into(),
                initial_state: "stopped".into(),
                states: vec!["stopped".into(), "playing".into(), "paused".into()],
                transitions: vec![
                    StateTransitionSpec {
                        from_state: "stopped".into(),
                        on_command: "cmd.play".into(),
                        to_state: "playing".into(),
                        guard: None,
                        emits_event: Some("ev.transport".into()),
                    },
                    StateTransitionSpec {
                        from_state: "playing".into(),
                        on_command: "cmd.pause".into(),
                        to_state: "paused".into(),
                        guard: None,
                        emits_event: Some("ev.transport".into()),
                    },
                    StateTransitionSpec {
                        from_state: "playing".into(),
                        on_command: "cmd.stop".into(),
                        to_state: "stopped".into(),
                        guard: None,
                        emits_event: Some("ev.transport".into()),
                    },
                    StateTransitionSpec {
                        from_state: "paused".into(),
                        on_command: "cmd.stop".into(),
                        to_state: "stopped".into(),
                        guard: None,
                        emits_event: Some("ev.transport".into()),
                    },
                ],
            }],
            commands: vec![
                CommandSpec {
                    id: "cmd.play".into(),
                    target_capability_id: Some("audio.playback.engine".into()),
                    parameter_type: None,
                    required_permission: None,
                    async_execution: false,
                    cancellable: false,
                    error_recovery: ErrorRecoveryPolicy::FailVisible,
                },
                CommandSpec {
                    id: "cmd.pause".into(),
                    target_capability_id: Some("audio.playback.engine".into()),
                    parameter_type: None,
                    required_permission: None,
                    async_execution: false,
                    cancellable: false,
                    error_recovery: ErrorRecoveryPolicy::FailVisible,
                },
                CommandSpec {
                    id: "cmd.stop".into(),
                    target_capability_id: Some("audio.playback.engine".into()),
                    parameter_type: None,
                    required_permission: None,
                    async_execution: false,
                    cancellable: false,
                    error_recovery: ErrorRecoveryPolicy::FailVisible,
                },
                CommandSpec {
                    id: "cmd.gain".into(),
                    target_capability_id: Some("audio.dsp.biquad_eq".into()),
                    parameter_type: Some(StateValueType::Float),
                    required_permission: None,
                    async_execution: false,
                    cancellable: false,
                    error_recovery: ErrorRecoveryPolicy::RollbackState,
                },
                CommandSpec {
                    id: "cmd.record".into(),
                    target_capability_id: Some("audio.input.capture".into()),
                    parameter_type: None,
                    required_permission: Some("perm.capture".into()),
                    async_execution: false,
                    cancellable: false,
                    error_recovery: ErrorRecoveryPolicy::FailVisible,
                },
            ],
            events: vec![EventSpec {
                id: "ev.transport".into(),
                payload_type: StateValueType::String,
                mutated_state_fields: vec![],
            }],
            data_flow_nodes: vec![
                DataFlowNodeSpec {
                    id: "src".into(),
                    kind: DataFlowNodeKind::Source,
                    capability_id: Some("audio.playback.engine".into()),
                    streaming: true,
                    max_buffer_frames: Some(1024),
                },
                DataFlowNodeSpec {
                    id: "eq".into(),
                    kind: DataFlowNodeKind::Transform,
                    capability_id: Some("audio.dsp.biquad_eq".into()),
                    streaming: true,
                    max_buffer_frames: Some(1024),
                },
            ],
            data_flow_edges: vec![DataFlowEdgeSpec {
                id: "src_to_eq".into(),
                from_node: "src".into(),
                from_port: "pcm".into(),
                to_node: "eq".into(),
                to_port: "in".into(),
                value_type: StateValueType::FloatSeries,
                unit: SemanticUnit::None,
                target_unit: None,
            }],
            bindings: vec![ControlBindingSpec {
                control_id: "gain_knob".into(),
                panel_id: "main".into(),
                component_kind: "rotary_dial".into(),
                label: "Gain".into(),
                state_field_id: Some("state.gain_db".into()),
                on_trigger_command: None,
                on_change_command: Some("cmd.gain".into()),
                two_way: true,
                loop_guard_max_depth: 4,
            }],
            permissions: vec![PermissionManifestEntry {
                permission_id: "perm.capture".into(),
                sensitivity: SensitivityClass::HardwareCapture,
                policy: PermissionPolicy::Denied,
                justification: "Microphone hardware capture requires explicit user consent.".into(),
            }],
            provenance: vec![],
            screenshot_ir: None,
        }
    }

    #[test]
    fn runtime_enforces_fsm_transitions_dataflow_permissions_and_persistence() {
        let ir = sample_runtime_ir();
        let mut rt = ApplicationRuntimeCore::from_ir(ir.clone()).unwrap();

        // Invalid FSM transition while stopped (`P16-02`).
        let invalid = rt.dispatch_command("cmd.pause", None).unwrap_err();
        assert!(matches!(invalid, RuntimeError::InvalidTransition { .. }));

        // Valid FSM sequence + data-flow propagation (`P16-02`, `P16-03`).
        let play_res = rt.dispatch_command("cmd.play", None).unwrap();
        assert_eq!(rt.fsm_state("transport"), Some("playing"));
        assert_eq!(play_res.propagated_nodes, vec!["src", "eq"]);

        // Sensitive command remains blocked until explicitly granted (`P16-08`).
        let denied = rt.dispatch_command("cmd.record", None).unwrap_err();
        assert!(matches!(denied, RuntimeError::PermissionDenied { .. }));

        // Valid ranged value updates state; out-of-range rejects and leaves value unchanged.
        rt.dispatch_command("cmd.gain", Some(StateValue::Float(6.0)))
            .unwrap();
        assert_eq!(rt.get_state("state.gain_db"), Some(&StateValue::Float(6.0)));
        assert!(matches!(
            rt.dispatch_command("cmd.gain", Some(StateValue::Float(99.0)))
                .unwrap_err(),
            RuntimeError::RangeViolation { .. }
        ));
        assert_eq!(rt.get_state("state.gain_db"), Some(&StateValue::Float(6.0)));

        // Persistence round-trip (`P16-09`).
        let snap = rt.snapshot();
        let mut rt2 = ApplicationRuntimeCore::from_ir(ir).unwrap();
        rt2.restore_snapshot(&snap).unwrap();
        assert_eq!(
            rt2.get_state("state.gain_db"),
            Some(&StateValue::Float(6.0))
        );
        assert_eq!(rt2.fsm_state("transport"), Some("playing"));

        // Safe reload rejects invalid IR while keeping state untouched (`P15-09`).
        let mut bad_ir = rt2.ir.clone();
        bad_ir.app_id.clear();
        assert!(rt2.reload_ir(bad_ir).is_err());
        assert_eq!(
            rt2.get_state("state.gain_db"),
            Some(&StateValue::Float(6.0))
        );
    }

    #[test]
    fn application_package_dir_seals_digests_and_registers_extension() {
        let ir = sample_runtime_ir();
        let urne = project_application_ir_to_urne(&ir).unwrap();
        let dir = std::env::temp_dir().join("doofusdock_app_pkg_test");
        let _ = fs::remove_dir_all(&dir);

        let mut manifest = ApplicationPackageManifest::default_paths(
            &ir.app_id,
            &ir.name,
            &ir.version,
            "themes/doofusdock-copper-deck",
            "abc123",
        );
        write_application_package_dir(&dir, &mut manifest, &ir, &urne, None).unwrap();

        let (loaded_manifest, loaded_ir) = load_and_validate_application_package_dir(&dir).unwrap();
        assert_eq!(loaded_ir.app_id, ir.app_id);
        assert!(loaded_manifest.file_digests.len() >= 6);

        // Tamper detection on digest mismatch (`P17-16`).
        let ir_file = dir.join(&loaded_manifest.application_ir_path);
        fs::write(&ir_file, b"{}").unwrap();
        assert!(load_and_validate_application_package_dir(&dir).is_err());

        // ExtensionRegistry registration (`P15-05`).
        let mut reg = ExtensionRegistry::new(ApiVersion { major: 1, minor: 0 });
        let ext_id = register_application_extension(&mut reg, &ir).unwrap();
        assert_eq!(ext_id, "app:sample_audio");

        let _ = fs::remove_dir_all(&dir);
    }
}
