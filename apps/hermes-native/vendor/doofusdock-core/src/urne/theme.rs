use super::{URNE_VERSION, UrneNode, UrneProjection, edge, hex_key, normalize_links, urne_node};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

impl UrneProjection {
    /// Project a validated theme package and its deterministic resolved snapshot.
    /// The manifest remains authoritative; binary asset bytes are never copied into URNE.
    pub fn from_theme(
        manifest: &crate::ThemeManifest,
        resolved: &crate::ResolvedTheme,
    ) -> Result<Self, crate::ThemeError> {
        manifest.validate()?;
        resolved.validate_snapshot()?;
        if resolved.theme_id != manifest.id
            || resolved.manifest_fingerprint != manifest.fingerprint()?
            || !manifest.variants.contains_key(&resolved.variant_id)
        {
            return Err(crate::ThemeError::new(
                crate::ThemeErrorCode::IncompatibleSnapshot,
                "Resolved theme snapshot does not match this validated manifest.",
                manifest.id.clone(),
            ));
        }
        let theme_id = format!("theme:{}", hex_key(&manifest.id));
        let mut projection = Self {
            version: URNE_VERSION,
            nodes: Vec::new(),
            edges: Vec::new(),
            diagnostics: Vec::new(),
            sources: BTreeMap::from([(
                "doofusdock.theme.package".into(),
                "validated versioned theme manifest (read-only projection)".into(),
            )]),
        };

        let mut package_metadata = serde_json::to_value(&manifest.metadata)
            .map_err(|error| theme_urne_error(error.to_string(), "metadata"))?
            .as_object()
            .cloned()
            .unwrap_or_default();
        package_metadata.insert(
            "schema_version".into(),
            Value::from(manifest.schema_version),
        );
        package_metadata.insert(
            "manifest_fingerprint".into(),
            Value::String(resolved.manifest_fingerprint.clone()),
        );
        package_metadata.insert(
            "resolved_variant".into(),
            Value::String(resolved.variant_id.clone()),
        );
        package_metadata.insert(
            "resolved_fingerprint".into(),
            Value::String(resolved.fingerprint.clone()),
        );
        package_metadata.insert(
            "provenance".into(),
            serde_json::to_value(&manifest.provenance)
                .map_err(|error| theme_urne_error(error.to_string(), "provenance"))?,
        );
        projection.nodes.push(theme_urne_node(
            "theme_package",
            theme_id.clone(),
            manifest.metadata.name.clone(),
            manifest.id.clone(),
            package_metadata,
        ));

        for (variant_id, variant) in &manifest.variants {
            let variant_node_id = format!(
                "theme-variant:{}:{}",
                hex_key(&manifest.id),
                hex_key(variant_id)
            );
            let mut metadata = Map::new();
            metadata.insert("variant_id".into(), Value::String(variant_id.clone()));
            metadata.insert("label".into(), Value::String(variant.label.clone()));
            metadata.insert(
                "extends".into(),
                variant
                    .extends
                    .clone()
                    .map(Value::String)
                    .unwrap_or(Value::Null),
            );
            metadata.insert(
                "selected".into(),
                Value::Bool(variant_id == &resolved.variant_id),
            );
            projection.nodes.push(theme_urne_node(
                "theme_variant",
                variant_node_id.clone(),
                variant.label.clone(),
                variant_id.clone(),
                metadata,
            ));
            projection
                .edges
                .push(edge(&theme_id, &variant_node_id, Map::new()));
            for (token_id, value) in &variant.tokens {
                let node_id = format!(
                    "theme-token:{}:variant:{}:{}",
                    hex_key(&manifest.id),
                    hex_key(variant_id),
                    hex_key(token_id)
                );
                let mut metadata = Map::new();
                metadata.insert("token_id".into(), Value::String(token_id.clone()));
                metadata.insert("layer".into(), Value::String(variant_id.clone()));
                metadata.insert(
                    "value".into(),
                    serde_json::to_value(value)
                        .map_err(|error| theme_urne_error(error.to_string(), token_id))?,
                );
                projection.nodes.push(theme_urne_node(
                    "theme_token",
                    node_id.clone(),
                    token_id.clone(),
                    token_id.clone(),
                    metadata,
                ));
                projection
                    .edges
                    .push(edge(&variant_node_id, &node_id, Map::new()));
            }
        }

        for (token_id, value) in &manifest.tokens {
            let node_id = format!(
                "theme-token:{}:base:{}",
                hex_key(&manifest.id),
                hex_key(token_id)
            );
            let mut metadata = Map::new();
            metadata.insert("token_id".into(), Value::String(token_id.clone()));
            metadata.insert("layer".into(), Value::String("base".into()));
            metadata.insert(
                "value".into(),
                serde_json::to_value(value)
                    .map_err(|error| theme_urne_error(error.to_string(), token_id))?,
            );
            projection.nodes.push(theme_urne_node(
                "theme_token",
                node_id.clone(),
                token_id.clone(),
                token_id.clone(),
                metadata,
            ));
            projection.edges.push(edge(&theme_id, &node_id, Map::new()));
        }

        for (component_id, component) in &manifest.components {
            let component_node_id = format!(
                "theme-component:{}:base:{}",
                hex_key(&manifest.id),
                hex_key(component_id)
            );
            let mut metadata = Map::new();
            metadata.insert("component_id".into(), Value::String(component_id.clone()));
            metadata.insert("layer".into(), Value::String("base".into()));
            projection.nodes.push(theme_urne_node(
                "theme_component",
                component_node_id.clone(),
                component_id.clone(),
                component_id.clone(),
                metadata,
            ));
            projection
                .edges
                .push(edge(&theme_id, &component_node_id, Map::new()));
            add_theme_states(
                &mut projection,
                &manifest.id,
                "base",
                component_id,
                component,
                &component_node_id,
            )?;
        }
        for (variant_id, variant) in &manifest.variants {
            let parent_id = format!(
                "theme-variant:{}:{}",
                hex_key(&manifest.id),
                hex_key(variant_id)
            );
            for (component_id, component) in &variant.components {
                let component_node_id = format!(
                    "theme-component:{}:{}:{}",
                    hex_key(&manifest.id),
                    hex_key(variant_id),
                    hex_key(component_id)
                );
                let mut metadata = Map::new();
                metadata.insert("component_id".into(), Value::String(component_id.clone()));
                metadata.insert("layer".into(), Value::String(variant_id.clone()));
                projection.nodes.push(theme_urne_node(
                    "theme_component",
                    component_node_id.clone(),
                    component_id.clone(),
                    component_id.clone(),
                    metadata,
                ));
                projection
                    .edges
                    .push(edge(&parent_id, &component_node_id, Map::new()));
                add_theme_states(
                    &mut projection,
                    &manifest.id,
                    variant_id,
                    component_id,
                    component,
                    &component_node_id,
                )?;
            }
        }

        for (parameter_id, parameter) in &manifest.parameters {
            let node_id = format!(
                "theme-parameter:{}:{}",
                hex_key(&manifest.id),
                hex_key(parameter_id)
            );
            let mut metadata = serde_json::to_value(parameter)
                .map_err(|error| theme_urne_error(error.to_string(), parameter_id))?
                .as_object()
                .cloned()
                .unwrap_or_default();
            metadata.insert("parameter_id".into(), Value::String(parameter_id.clone()));
            projection.nodes.push(theme_urne_node(
                "theme_parameter",
                node_id.clone(),
                parameter_id.clone(),
                parameter_id.clone(),
                metadata,
            ));
            projection.edges.push(edge(&theme_id, &node_id, Map::new()));
        }
        for asset in &manifest.assets {
            let node_id = format!(
                "theme-asset:{}:{}",
                hex_key(&manifest.id),
                hex_key(&asset.id)
            );
            let mut metadata = serde_json::to_value(asset)
                .map_err(|error| theme_urne_error(error.to_string(), &asset.id))?
                .as_object()
                .cloned()
                .unwrap_or_default();
            metadata.remove("provenance");
            metadata.insert("asset_id".into(), Value::String(asset.id.clone()));
            metadata.insert(
                "provenance".into(),
                asset
                    .provenance
                    .as_ref()
                    .map(|source| serde_json::to_value(source).unwrap_or(Value::Null))
                    .unwrap_or(Value::Null),
            );
            metadata.insert(
                "resolved_enabled".into(),
                Value::Bool(
                    resolved
                        .assets
                        .iter()
                        .any(|active| active.id == asset.id && active.enabled),
                ),
            );
            projection.nodes.push(theme_urne_node(
                "theme_asset",
                node_id.clone(),
                asset.id.clone(),
                asset.path.clone(),
                metadata,
            ));
            projection.edges.push(edge(&theme_id, &node_id, Map::new()));
        }
        for dependency in &manifest.dependencies {
            let node_id = format!(
                "theme-dependency:{}:{}",
                hex_key(&manifest.id),
                hex_key(&dependency.id)
            );
            let mut metadata = serde_json::to_value(dependency)
                .map_err(|error| theme_urne_error(error.to_string(), &dependency.id))?
                .as_object()
                .cloned()
                .unwrap_or_default();
            metadata.insert("dependency_id".into(), Value::String(dependency.id.clone()));
            projection.nodes.push(theme_urne_node(
                "theme_dependency",
                node_id.clone(),
                dependency.id.clone(),
                dependency.id.clone(),
                metadata,
            ));
            projection.edges.push(edge(&theme_id, &node_id, Map::new()));
        }

        let validation_id = format!(
            "theme-validation:{}:{}",
            hex_key(&manifest.id),
            hex_key(&resolved.variant_id)
        );
        let mut validation_metadata = Map::new();
        validation_metadata.insert(
            "variant_id".into(),
            Value::String(resolved.variant_id.clone()),
        );
        validation_metadata.insert(
            "contrast".into(),
            serde_json::to_value(&resolved.contrast)
                .map_err(|error| theme_urne_error(error.to_string(), "contrast"))?,
        );
        validation_metadata.insert(
            "diagnostics".into(),
            serde_json::to_value(&resolved.diagnostics)
                .map_err(|error| theme_urne_error(error.to_string(), "diagnostics"))?,
        );
        validation_metadata.insert(
            "value_sources".into(),
            serde_json::to_value(&resolved.value_sources)
                .map_err(|error| theme_urne_error(error.to_string(), "value_sources"))?,
        );
        validation_metadata.insert(
            "resolved_tokens".into(),
            serde_json::to_value(&resolved.tokens)
                .map_err(|error| theme_urne_error(error.to_string(), "resolved_tokens"))?,
        );
        validation_metadata.insert(
            "resolved_components".into(),
            serde_json::to_value(&resolved.components)
                .map_err(|error| theme_urne_error(error.to_string(), "resolved_components"))?,
        );
        validation_metadata.insert(
            "parameter_values".into(),
            serde_json::to_value(&resolved.parameters)
                .map_err(|error| theme_urne_error(error.to_string(), "parameter_values"))?,
        );
        validation_metadata.insert(
            "resolved_fingerprint".into(),
            Value::String(resolved.fingerprint.clone()),
        );
        projection.nodes.push(theme_urne_node(
            "theme_validation",
            validation_id.clone(),
            "Resolved theme validation".into(),
            resolved.fingerprint.clone(),
            validation_metadata,
        ));
        projection
            .edges
            .push(edge(&theme_id, &validation_id, Map::new()));

        if projection.nodes.len() > crate::theme::MAX_URNE_NODES {
            return Err(crate::ThemeError::new(
                crate::ThemeErrorCode::ResourceLimit,
                "Theme URNE projection exceeds 4096 nodes.",
                manifest.id.clone(),
            ));
        }
        for node in &mut projection.nodes {
            node.source = "doofusdock.theme".into();
        }
        projection.edges.sort_by(|a, b| {
            (a.edge_type.as_str(), a.source.as_str(), a.target.as_str()).cmp(&(
                b.edge_type.as_str(),
                b.source.as_str(),
                b.target.as_str(),
            ))
        });
        normalize_links(&mut projection);
        Ok(projection)
    }
}

fn theme_urne_error(message: String, context: &str) -> crate::ThemeError {
    crate::ThemeError::new(crate::ThemeErrorCode::InvalidJson, message, context)
}

fn theme_urne_node(
    node_type: &str,
    id: String,
    label: String,
    source_ref: String,
    metadata: Map<String, Value>,
) -> UrneNode {
    let mut node = urne_node(node_type, id, label, source_ref, vec![], vec![], metadata);
    node.source = "doofusdock.theme".into();
    node
}

fn add_theme_states(
    projection: &mut UrneProjection,
    theme_id: &str,
    layer: &str,
    component_id: &str,
    component: &crate::ThemeComponent,
    parent_id: &str,
) -> Result<(), crate::ThemeError> {
    for (state_id, state) in &component.states {
        let id = format!(
            "theme-state:{}:{}:{}:{}",
            hex_key(theme_id),
            hex_key(layer),
            hex_key(component_id),
            hex_key(state_id)
        );
        let metadata = serde_json::to_value(state)
            .map_err(|error| theme_urne_error(error.to_string(), state_id))?
            .as_object()
            .cloned()
            .unwrap_or_default();
        projection.nodes.push(theme_urne_node(
            "theme_state",
            id.clone(),
            state_id.clone(),
            state_id.clone(),
            metadata,
        ));
        projection.edges.push(edge(parent_id, &id, Map::new()));
    }
    Ok(())
}
