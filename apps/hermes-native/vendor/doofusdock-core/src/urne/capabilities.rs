use super::{UrneDiagnostic, UrneProjection, hex_key, typed_edge, urne_node};
use crate::DockError;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, HashSet};

pub(super) fn append_capability_projection(
    projection: &mut UrneProjection,
    registry: &crate::ExtensionRegistry,
    host_id: &str,
    host: &crate::HostCapabilities,
) -> Result<(), DockError> {
    host.validate()?;
    if host_id.is_empty() || host_id.len() > 4096 {
        return Err(DockError::new(
            crate::ErrorCode::InvalidId,
            "Capability projection requires a nonempty bounded host ID.",
            host_id,
        ));
    }
    projection.sources.insert(
        "doofusdock.capabilities".into(),
        "ExtensionRegistry declarations evaluated against supplied HostCapabilities".into(),
    );
    let host_node = format!("host:{}", hex_key(host_id));
    projection.nodes.push(urne_node(
        "host",
        host_node.clone(),
        host_id.into(),
        host_id.into(),
        vec![],
        vec![],
        serde_json::json!({
            "dock_kind": "host_capability_context",
            "host_id": host_id,
            "capability_count": host.supported.len(),
        })
        .as_object()
        .cloned()
        .unwrap_or_default(),
    ));

    let mut capability_ids = BTreeMap::<String, String>::new();
    let mut operation_ids = HashSet::new();
    for name in &host.supported {
        let id = format!("capability:{}", hex_key(name));
        capability_ids.insert(name.clone(), id.clone());
        projection.nodes.push(urne_node(
            "capability",
            id.clone(),
            name.clone(),
            name.clone(),
            vec![host_node.clone()],
            vec![],
            serde_json::json!({
                "dock_kind": "host_capability",
                "capability_id": name,
                "available_on_host": true,
            })
            .as_object()
            .cloned()
            .unwrap_or_default(),
        ));
        projection
            .edges
            .push(typed_edge(&host_node, &id, "supports"));
    }

    for snapshot in registry.capability_snapshot(host) {
        let provider_id = format!("provider:{}", hex_key(&snapshot.id));
        let missing: Vec<_> = snapshot.missing_capabilities.clone();
        let mut metadata = serde_json::to_value(&snapshot)
            .map_err(|error| {
                DockError::new(
                    crate::ErrorCode::InvalidLayout,
                    "Extension capability snapshot could not be serialized.",
                    error.to_string(),
                )
            })?
            .as_object()
            .cloned()
            .unwrap_or_default();
        metadata.insert(
            "dock_kind".into(),
            Value::String("extension_provider".into()),
        );
        projection.nodes.push(urne_node(
            "extension_provider",
            provider_id.clone(),
            snapshot.id.clone(),
            snapshot.id.clone(),
            vec![host_node.clone()],
            vec![],
            metadata,
        ));
        projection
            .edges
            .push(typed_edge(&host_node, &provider_id, "evaluates"));
        if snapshot.kind == crate::ExtensionKind::Transition {
            let transition_id = format!("transition:{}", hex_key(&snapshot.id));
            let host_availability = match snapshot.supported_on_host {
                Some(true) => "supported",
                Some(false) => "unsupported",
                None => "not_assessed",
            };
            projection.nodes.push(urne_node(
                "transition_capability",
                transition_id.clone(),
                snapshot.id.clone(),
                snapshot.id.clone(),
                vec![provider_id.clone()],
                vec![],
                serde_json::json!({
                    "dock_kind": "registered_transition",
                    "transition_id": snapshot.id,
                    "provider_id": snapshot.id,
                    "provider_version": snapshot.version,
                    "operation": "duration_ms",
                    "request_fields": ["duration_ms", "reduced_motion", "host_capabilities"],
                    "request_schema": {
                        "type": "object",
                        "required": ["duration_ms", "reduced_motion", "host_capabilities"],
                        "additionalProperties": false,
                        "properties": {
                            "duration_ms": {"type": "integer", "minimum": 0, "maximum": 60000},
                            "reduced_motion": {"type": "boolean"},
                            "host_capabilities": {"type": "array", "items": {"type": "string", "maxLength": 256}, "maxItems": 128}
                        }
                    },
                    "host_availability": host_availability,
                    "missing_host_capabilities": snapshot.missing_capabilities.clone(),
                    "host_reason_unavailable": snapshot.reason_unavailable.clone(),
                    "callback_invoked": false,
                })
                .as_object()
                .cloned()
                .unwrap_or_default(),
            ));
            projection.edges.push(typed_edge(
                &provider_id,
                &transition_id,
                "provides_transition",
            ));
        }
        for (values, relationship) in [
            (&snapshot.provided_capabilities, "provides"),
            (&snapshot.required_capabilities, "requires"),
            (&snapshot.incompatible_capabilities, "incompatible_with"),
        ] {
            for name in values {
                let capability_id = capability_ids.entry(name.clone()).or_insert_with(|| {
                    let id = format!("capability:{}", hex_key(name));
                    projection.nodes.push(urne_node(
                        "capability",
                        id.clone(),
                        name.clone(),
                        name.clone(),
                        vec![],
                        vec![],
                        serde_json::json!({
                            "dock_kind": "declared_capability",
                            "capability_id": name,
                            "available_on_host": host.supported.contains(name),
                        })
                        .as_object()
                        .cloned()
                        .unwrap_or_default(),
                    ));
                    id
                });
                projection
                    .edges
                    .push(typed_edge(&provider_id, capability_id, relationship));
            }
        }
        for operation in &snapshot.operations {
            let operation_id = format!("operation:{}", hex_key(operation));
            if operation_ids.insert(operation_id.clone()) {
                projection.nodes.push(urne_node(
                    "operation",
                    operation_id.clone(),
                    operation.clone(),
                    operation.clone(),
                    vec![],
                    vec![],
                    serde_json::json!({
                        "dock_kind": "registered_operation",
                        "operation_id": operation,
                    })
                    .as_object()
                    .cloned()
                    .unwrap_or_default(),
                ));
            }
            projection.edges.push(typed_edge(
                &provider_id,
                &operation_id,
                "supports_operation",
            ));
        }
        for name in missing {
            projection.diagnostics.push(UrneDiagnostic {
                code: "missing_host_capability".into(),
                message: format!(
                    "Host {host_id} lacks required capability {name} for {}.",
                    snapshot.id
                ),
                source: "doofusdock.capabilities".into(),
                node_id: provider_id.clone(),
            });
        }
    }
    append_builtin_operation_projection(projection, &host_node, host)?;
    Ok(())
}

pub(super) fn append_builtin_operation_projection(
    projection: &mut UrneProjection,
    host_node: &str,
    host: &crate::HostCapabilities,
) -> Result<(), DockError> {
    projection.sources.insert(
        "doofusdock.builtin_operations".into(),
        "built-in operation families evaluated against supplied HostCapabilities".into(),
    );
    let operation_catalog = crate::builtin_operation_catalog(host)?;
    for support in crate::builtin_operation_support(host)? {
        let mut operation_schemas = Map::new();
        for name in &support.operation_names {
            let descriptor = operation_catalog
                .iter()
                .find(|entry| entry.name == *name)
                .ok_or_else(|| {
                    DockError::new(
                        crate::ErrorCode::InvalidLayout,
                        "Built-in operation catalog is missing a support-family member.",
                        name,
                    )
                })?;
            operation_schemas.insert(name.clone(), descriptor.request_schema.clone());
        }
        let support_id = format!(
            "builtin-operation-support:{}:{}",
            host_node.strip_prefix("host:").unwrap_or_default(),
            hex_key(&support.id)
        );
        projection.nodes.push(urne_node(
            "builtin_operation_support",
            support_id.clone(),
            support.id.clone(),
            support.id.clone(),
            vec![host_node.to_owned()],
            vec![],
            serde_json::json!({
                "dock_kind": "builtin_operation_support",
                "operation_family_id": support.id,
                "operation_names": support.operation_names,
                "core_available": support.core_available,
                "host_available": support.host_available,
                "required_host_capabilities": support.required_host_capabilities,
                "required_any_host_capabilities": support.required_any_host_capabilities,
                "missing_host_capabilities": support.missing_host_capabilities,
                "applicable_target_kinds": support.applicable_target_kinds,
                "constraints": support.constraints,
                "operation_schemas": operation_schemas,
                "request_encoding": {
                    "format": "serde_adjacent_tagged_enum",
                    "discriminator": "operation",
                    "arguments_field": "arguments",
                    "unknown_fields": "rejected",
                },
                "reason": support.reason,
            })
            .as_object()
            .cloned()
            .unwrap_or_default(),
        ));
        projection.edges.push(typed_edge(
            host_node,
            &support_id,
            "evaluates_operation_support",
        ));
        for name in &support.operation_names {
            let operation_id = format!("builtin-operation:{}", hex_key(name));
            if !projection.nodes.iter().any(|node| node.id == operation_id) {
                projection.nodes.push(urne_node(
                    "operation",
                    operation_id.clone(),
                    name.clone(),
                    name.clone(),
                    vec![],
                    vec![],
                    serde_json::json!({
                        "dock_kind": "builtin_operation",
                        "operation_id": name,
                    })
                    .as_object()
                    .cloned()
                    .unwrap_or_default(),
                ));
            }
            projection
                .edges
                .push(typed_edge(&support_id, &operation_id, "supports_operation"));
        }
        for capability in &support.required_host_capabilities {
            let capability_id = format!("capability:{}", hex_key(capability));
            if !projection.nodes.iter().any(|node| node.id == capability_id) {
                projection.nodes.push(urne_node(
                    "capability",
                    capability_id.clone(),
                    capability.clone(),
                    capability.clone(),
                    vec![],
                    vec![],
                    serde_json::json!({
                        "dock_kind": "declared_capability",
                        "capability_id": capability,
                        "available_on_host": host.supported.contains(capability),
                    })
                    .as_object()
                    .cloned()
                    .unwrap_or_default(),
                ));
            }
            projection.edges.push(typed_edge(
                &support_id,
                &capability_id,
                "requires_host_capability",
            ));
        }
        if !support.host_available {
            projection.diagnostics.push(UrneDiagnostic {
                code: "built_in_operation_unavailable_on_host".into(),
                message: support.reason,
                source: "doofusdock.builtin_operations".into(),
                node_id: support_id,
            });
        }
    }
    Ok(())
}

pub(super) fn append_host_capability_report(
    projection: &mut UrneProjection,
    report: &crate::HostCapabilityReport,
) -> Result<(), DockError> {
    projection.sources.insert(
        "doofusdock.host_diagnostics".into(),
        "Host API availability paired with explicit synthetic or physical evidence".into(),
    );
    let host_id = format!("host:{}", hex_key(&report.host_id));
    let Some(host_node) = projection.nodes.iter_mut().find(|node| node.id == host_id) else {
        return Err(DockError::new(
            crate::ErrorCode::NotFound,
            "Host diagnostic report has no matching capability context.",
            &report.host_id,
        ));
    };
    host_node.metadata.insert(
        "diagnostic_count".into(),
        Value::from(report.observations.len()),
    );
    host_node
        .metadata
        .insert("diagnostic_schema_version".into(), Value::from(1));

    for observation in &report.observations {
        let capability_node_id = format!("capability:{}", hex_key(&observation.capability_id));
        if let Some(capability_node) = projection
            .nodes
            .iter_mut()
            .find(|node| node.id == capability_node_id)
        {
            capability_node.metadata.insert(
                "availability".into(),
                Value::String(availability_name(observation.availability).into()),
            );
            capability_node.metadata.insert(
                "verification_evidence".into(),
                Value::String(evidence_name(observation.evidence).into()),
            );
            capability_node.metadata.insert(
                "evidence_details".into(),
                Value::String(observation.details.clone()),
            );
        } else {
            projection.nodes.push(urne_node(
                "capability",
                capability_node_id.clone(),
                observation.capability_id.clone(),
                observation.capability_id.clone(),
                vec![host_id.clone()],
                vec![],
                serde_json::json!({
                    "dock_kind": "host_capability_observation",
                    "capability_id": observation.capability_id,
                    "available_on_host": observation.availability == crate::HostCapabilityAvailability::Available,
                    "availability": availability_name(observation.availability),
                    "verification_evidence": evidence_name(observation.evidence),
                    "evidence_details": observation.details,
                })
                .as_object()
                .cloned()
                .unwrap_or_default(),
            ));
            projection.edges.push(typed_edge(
                &host_id,
                &capability_node_id,
                "reports_capability",
            ));
        }

        let diagnostic_id = format!(
            "host-capability-report:{}:{}",
            hex_key(&report.host_id),
            hex_key(&observation.capability_id)
        );
        projection.nodes.push(urne_node(
            "host_capability_diagnostic",
            diagnostic_id.clone(),
            observation.capability_id.clone(),
            observation.capability_id.clone(),
            vec![host_id.clone()],
            vec![],
            serde_json::json!({
                "dock_kind": "host_capability_diagnostic",
                "capability_id": observation.capability_id,
                "availability": availability_name(observation.availability),
                "verification_evidence": evidence_name(observation.evidence),
                "details": observation.details,
            })
            .as_object()
            .cloned()
            .unwrap_or_default(),
        ));
        projection
            .edges
            .push(typed_edge(&host_id, &diagnostic_id, "reports"));
        projection.edges.push(typed_edge(
            &diagnostic_id,
            &capability_node_id,
            "describes_capability",
        ));
    }
    Ok(())
}

pub(super) fn append_renderer_capability_report(
    projection: &mut UrneProjection,
    report: &crate::RendererCapabilityReport,
) -> Result<(), DockError> {
    projection.sources.insert(
        "doofusdock.renderer_capabilities".into(),
        "renderer adapter declarations (read-only capability report)".into(),
    );
    let renderer_id = format!("renderer:{}", hex_key(&report.renderer_id));
    if projection.nodes.iter().any(|node| node.id == renderer_id) {
        return Err(DockError::new(
            crate::ErrorCode::Conflict,
            "Renderer capability report is already present in this URNE projection.",
            &report.renderer_id,
        ));
    }
    projection.nodes.push(urne_node(
        "renderer",
        renderer_id.clone(),
        report.renderer_id.clone(),
        report.renderer_id.clone(),
        vec![],
        vec![],
        serde_json::json!({
            "dock_kind": "renderer_capability_context",
            "renderer_id": report.renderer_id,
            "capability_count": report.observations.len(),
        })
        .as_object()
        .cloned()
        .unwrap_or_default(),
    ));
    for observation in &report.observations {
        let availability = renderer_availability_name(observation.availability);
        let capability_id = format!(
            "renderer-capability:{}:{}",
            hex_key(&report.renderer_id),
            hex_key(&observation.capability_id)
        );
        projection.nodes.push(urne_node(
            "renderer_capability",
            capability_id.clone(),
            observation.capability_id.clone(),
            observation.capability_id.clone(),
            vec![renderer_id.clone()],
            vec![],
            serde_json::json!({
                "dock_kind": "renderer_capability",
                "capability_id": observation.capability_id,
                "availability": availability,
                "details": observation.details,
            })
            .as_object()
            .cloned()
            .unwrap_or_default(),
        ));
        projection.edges.push(typed_edge(
            &renderer_id,
            &capability_id,
            "reports_capability",
        ));
        if observation.availability != crate::RendererCapabilityAvailability::Available {
            let diagnostic_id = format!(
                "renderer-diagnostic:{}:{}",
                hex_key(&report.renderer_id),
                hex_key(&observation.capability_id)
            );
            projection.nodes.push(urne_node(
                "renderer_capability_diagnostic",
                diagnostic_id.clone(),
                observation.capability_id.clone(),
                observation.capability_id.clone(),
                vec![renderer_id.clone()],
                vec![],
                serde_json::json!({
                    "dock_kind": "renderer_capability_diagnostic",
                    "availability": availability,
                    "details": observation.details,
                })
                .as_object()
                .cloned()
                .unwrap_or_default(),
            ));
            projection.edges.push(typed_edge(
                &renderer_id,
                &diagnostic_id,
                "reports_limitation",
            ));
            projection.edges.push(typed_edge(
                &diagnostic_id,
                &capability_id,
                "describes_capability",
            ));
            projection.diagnostics.push(UrneDiagnostic {
                code: match observation.availability {
                    crate::RendererCapabilityAvailability::Available => unreachable!(),
                    crate::RendererCapabilityAvailability::Unavailable => {
                        "renderer_capability_unavailable"
                    }
                    crate::RendererCapabilityAvailability::NotImplemented => {
                        "renderer_capability_not_implemented"
                    }
                }
                .into(),
                message: observation.details.clone(),
                source: "doofusdock.renderer_capabilities".into(),
                node_id: diagnostic_id,
            });
        }
    }
    Ok(())
}

pub(super) fn append_effect_capability_report(
    projection: &mut UrneProjection,
    report: &crate::EffectCapabilityReport,
) -> Result<(), DockError> {
    projection.sources.insert(
        "doofusdock.effect_capabilities".into(),
        "presentation effect catalog (read-only schema and capability report)".into(),
    );
    let provider_id = format!("effect-provider:{}", hex_key(&report.provider_id));
    if projection.nodes.iter().any(|node| node.id == provider_id) {
        return Err(DockError::new(
            crate::ErrorCode::Conflict,
            "Effect capability report is already present in this URNE projection.",
            &report.provider_id,
        ));
    }
    projection.nodes.push(urne_node(
        "effect_provider",
        provider_id.clone(),
        report.provider_id.clone(),
        report.provider_id.clone(),
        vec![],
        vec![],
        serde_json::json!({
            "dock_kind": "scene_effect_provider",
            "provider_id": report.provider_id,
            "effect_count": report.observations.len(),
            "callback_invoked": false,
        })
        .as_object()
        .cloned()
        .unwrap_or_default(),
    ));

    let mut capability_ids = projection
        .nodes
        .iter()
        .filter(|node| node.node_type == "capability")
        .filter_map(|node| {
            node.metadata
                .get("capability_id")
                .and_then(Value::as_str)
                .map(|name| (name.to_owned(), node.id.clone()))
        })
        .collect::<BTreeMap<_, _>>();
    for observation in &report.observations {
        let effect_id = format!(
            "effect-capability:{}:{}",
            hex_key(&report.provider_id),
            hex_key(&observation.effect_id)
        );
        projection.nodes.push(urne_node(
            "effect_capability",
            effect_id.clone(),
            observation.effect_id.clone(),
            observation.effect_id.clone(),
            vec![provider_id.clone()],
            vec![],
            serde_json::json!({
                "dock_kind": "scene_effect_capability",
                "provider_id": report.provider_id,
                "effect_id": observation.effect_id,
                "availability": renderer_availability_name(observation.availability),
                "request_schema": observation.schema,
                "provided_capabilities": observation.provided_capabilities,
                "required_capabilities": observation.required_capabilities,
                "details": observation.details,
                "callback_invoked": false,
            })
            .as_object()
            .cloned()
            .unwrap_or_default(),
        ));
        projection
            .edges
            .push(typed_edge(&provider_id, &effect_id, "provides_effect"));
        for (values, relationship) in [
            (&observation.provided_capabilities, "provides"),
            (&observation.required_capabilities, "requires"),
        ] {
            for name in values {
                let capability_id = capability_ids.entry(name.clone()).or_insert_with(|| {
                    let id = format!("capability:{}", hex_key(name));
                    projection.nodes.push(urne_node(
                        "capability",
                        id.clone(),
                        name.clone(),
                        name.clone(),
                        vec![],
                        vec![],
                        serde_json::json!({
                            "dock_kind": "declared_effect_capability",
                            "capability_id": name,
                        })
                        .as_object()
                        .cloned()
                        .unwrap_or_default(),
                    ));
                    id
                });
                projection
                    .edges
                    .push(typed_edge(&effect_id, capability_id, relationship));
            }
        }
    }
    Ok(())
}

pub(super) fn append_operation_preflight(
    projection: &mut UrneProjection,
    report: &crate::OperationPreflightReport,
) -> Result<(), DockError> {
    let Some(layout_node) = projection.nodes.iter().find(|node| {
        node.node_type == "layout"
            && node.metadata.get("layout_id") == Some(&Value::String(report.document_id.clone()))
    }) else {
        return Err(DockError::new(
            crate::ErrorCode::NotFound,
            "Operation preflight document is not present in this projection.",
            &report.document_id,
        ));
    };
    if layout_node.metadata.get("revision") != Some(&Value::from(report.source_revision)) {
        return Err(DockError::new(
            crate::ErrorCode::Conflict,
            "Operation preflight belongs to a different layout revision.",
            format!(
                "report={}:projection={:?}",
                report.source_revision,
                layout_node.metadata.get("revision")
            ),
        ));
    }
    let layout_id = layout_node.id.clone();
    let preflight_id = format!(
        "operation-preflight:{}:{}:{}",
        hex_key(&report.document_id),
        report.source_revision,
        hex_key(&report.operation_id)
    );
    if projection.nodes.iter().any(|node| node.id == preflight_id) {
        return Err(DockError::new(
            crate::ErrorCode::Conflict,
            "Operation preflight report is already present in this projection.",
            &report.operation_id,
        ));
    }
    let operation_id = format!("builtin-operation:{}", hex_key(&report.operation_id));
    if !projection.nodes.iter().any(|node| node.id == operation_id) {
        projection.nodes.push(urne_node(
            "operation",
            operation_id.clone(),
            report.operation_id.clone(),
            report.operation_id.clone(),
            vec![],
            vec![],
            serde_json::json!({
                "dock_kind": "builtin_operation",
                "operation_id": report.operation_id,
            })
            .as_object()
            .cloned()
            .unwrap_or_default(),
        ));
    }
    projection.nodes.push(urne_node(
        "operation_preflight",
        preflight_id.clone(),
        report.operation_id.clone(),
        report.operation_id.clone(),
        vec![layout_id.clone()],
        vec![],
        serde_json::json!({
            "dock_kind": "operation_preflight",
            "document_id": report.document_id,
            "source_revision": report.source_revision,
            "operation_id": report.operation_id,
            "target_ids": report.target_ids,
            "core_available": report.core_available,
            "host_available": report.host_available,
            "supported": report.supported,
            "required_host_capabilities": report.required_host_capabilities,
            "required_any_host_capabilities": report.required_any_host_capabilities,
            "missing_host_capabilities": report.missing_host_capabilities,
            "rejection_code": report.rejection_code,
            "reason": report.reason,
        })
        .as_object()
        .cloned()
        .unwrap_or_default(),
    ));
    projection
        .edges
        .push(typed_edge(&layout_id, &preflight_id, "preflights"));
    projection
        .edges
        .push(typed_edge(&preflight_id, &operation_id, "checks_operation"));
    for capability in &report.missing_host_capabilities {
        let capability_id = format!("capability:{}", hex_key(capability));
        if !projection.nodes.iter().any(|node| node.id == capability_id) {
            projection.nodes.push(urne_node(
                "capability",
                capability_id.clone(),
                capability.clone(),
                capability.clone(),
                vec![],
                vec![],
                serde_json::json!({
                    "dock_kind": "declared_capability",
                    "capability_id": capability,
                    "available_on_host": false,
                })
                .as_object()
                .cloned()
                .unwrap_or_default(),
            ));
        }
        projection.edges.push(typed_edge(
            &preflight_id,
            &capability_id,
            "missing_host_capability",
        ));
    }
    if !report.supported {
        let (code, source) = if !report.core_available {
            ("operation_preflight_rejected", "doofusdock.operations")
        } else {
            (
                "operation_host_capability_missing",
                "doofusdock.capabilities",
            )
        };
        projection.diagnostics.push(UrneDiagnostic {
            code: code.into(),
            message: report.reason.clone(),
            source: source.into(),
            node_id: preflight_id,
        });
    }
    Ok(())
}

fn renderer_availability_name(value: crate::RendererCapabilityAvailability) -> &'static str {
    match value {
        crate::RendererCapabilityAvailability::Available => "available",
        crate::RendererCapabilityAvailability::Unavailable => "unavailable",
        crate::RendererCapabilityAvailability::NotImplemented => "not_implemented",
    }
}

fn availability_name(value: crate::HostCapabilityAvailability) -> &'static str {
    match value {
        crate::HostCapabilityAvailability::Available => "available",
        crate::HostCapabilityAvailability::Unavailable => "unavailable",
        crate::HostCapabilityAvailability::NotImplemented => "not_implemented",
    }
}

fn evidence_name(value: crate::HostCapabilityEvidence) -> &'static str {
    match value {
        crate::HostCapabilityEvidence::ApiDeclared => "api_declared",
        crate::HostCapabilityEvidence::SyntheticContract => "synthetic_contract",
        crate::HostCapabilityEvidence::PhysicalSmokeTest => "physical_smoke_test",
        crate::HostCapabilityEvidence::NotVerified => "not_verified",
    }
}
