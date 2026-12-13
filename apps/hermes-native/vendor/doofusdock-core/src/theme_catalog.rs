//! Generic, toolkit-independent theme package catalog, path-traversal-safe
//! resource resolution checks, deterministic content hashing, cache identity keys,
//! and luminance-based light/dark contrast classification.

use crate::{MaterialKind, RenderingMethod, ThemeIr, ThemeManifest, ThemeValue};
pub use doofus_ucm::sha256_hex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Component, Path, PathBuf};

/// Maximum size for any single scanned package file (16 MiB) during digest/validation.
pub const MAX_THEME_RESOURCE_BYTES: u64 = 16 * 1024 * 1024;
/// Maximum cumulative scanned resource bytes per package (64 MiB).
pub const MAX_THEME_PACKAGE_BYTES: u64 = 64 * 1024 * 1024;

/// Installation precedence scope for discovered theme packages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeInstallScope {
    Bundled = 0,
    Workspace = 1,
    User = 2,
    External = 3,
}

/// Authoritative source location for a discovered theme package.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemePackageSource {
    Bundled { package_id: String },
    Directory { root: PathBuf },
}

impl ThemePackageSource {
    pub fn label(&self) -> String {
        match self {
            Self::Bundled { package_id } => format!("bundled://{package_id}"),
            Self::Directory { root } => root.display().to_string(),
        }
    }

    pub fn directory(&self) -> Option<&Path> {
        match self {
            Self::Directory { root } => Some(root.as_path()),
            Self::Bundled { .. } => None,
        }
    }
}

/// Variant metadata entry belonging to a package.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeVariantEntry {
    pub variant_id: String,
    pub full_id: String,
    pub label: String,
    pub inferred_dark_surface: bool,
}

/// Inventory of resources discovered in a theme package directory or bundle.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeResourceAvailability {
    pub has_theme_ir: bool,
    pub has_stylesheet: bool,
    pub asset_count: usize,
    pub shader_count: usize,
    pub is_compiled: bool,
    pub resource_errors: Vec<String>,
}

/// Complete catalog entry for one discovered theme package.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeCatalogEntry {
    pub package_id: String,
    pub name: String,
    pub version: String,
    pub source: ThemePackageSource,
    pub scope: ThemeInstallScope,
    pub content_sha256: String,
    pub variants: Vec<ThemeVariantEntry>,
    pub default_variant: String,
    pub resources: ThemeResourceAvailability,
    pub renderer_requirements: Vec<String>,
    pub compatible: bool,
    pub validation_error: Option<String>,
    pub provenance: Option<String>,
}

/// Recorded identity collision resolved deterministically by installation precedence.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemePackageConflict {
    pub package_id: String,
    pub winner_source: String,
    pub shadowed_source: String,
}

/// Authoritative cache key distinguishing runtime theme loads (including live reload digests).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ThemeCacheIdentity {
    pub package_id: String,
    pub variant: String,
    pub source_label: String,
    pub version: String,
    pub content_sha256: String,
    pub backend: String,
    pub shaders_enabled: bool,
    pub typography_digest: String,
}

/// Canonical, deterministic theme package catalog supporting bundled, workspace,
/// user, and external theme packages without package-specific Rust code.
#[derive(Clone, Debug, Default)]
pub struct ThemePackageCatalog {
    entries: BTreeMap<String, ThemeCatalogEntry>,
    manifests: BTreeMap<String, ThemeManifest>,
    conflicts: Vec<ThemePackageConflict>,
}

impl ThemePackageCatalog {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn entries(&self) -> &BTreeMap<String, ThemeCatalogEntry> {
        &self.entries
    }

    pub fn conflicts(&self) -> &[ThemePackageConflict] {
        &self.conflicts
    }

    pub fn entry(&self, package_id: &str) -> Option<&ThemeCatalogEntry> {
        self.entries.get(package_id)
    }

    pub fn manifest(&self, package_id: &str) -> Option<&ThemeManifest> {
        self.manifests.get(package_id)
    }

    /// Return deterministically ordered `(full_id, display_label)` choices across compatible packages.
    pub fn variant_choices(&self) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for entry in self.entries.values() {
            if !entry.compatible {
                continue;
            }
            for var in &entry.variants {
                out.push((var.full_id.clone(), var.label.clone()));
            }
        }
        out
    }

    /// Register a bundled JSON manifest with content digest tracking.
    pub fn register_bundled_json(&mut self, json: &str) -> Result<ThemeCatalogEntry, String> {
        let manifest = ThemeManifest::parse_json(json).map_err(|e| e.to_string())?;
        manifest.validate().map_err(|e| e.to_string())?;
        let digest = sha256_hex(json.as_bytes());
        let name = display_package_name(&manifest.metadata.name);
        let default_variant = choose_default_variant(&manifest, None);
        let variants = build_variant_entries(&manifest, name, None);
        let entry = ThemeCatalogEntry {
            package_id: manifest.id.clone(),
            name: name.to_owned(),
            version: manifest.metadata.version.clone(),
            source: ThemePackageSource::Bundled {
                package_id: manifest.id.clone(),
            },
            scope: ThemeInstallScope::Bundled,
            content_sha256: digest,
            variants,
            default_variant,
            resources: ThemeResourceAvailability::default(),
            renderer_requirements: Vec::new(),
            compatible: true,
            validation_error: None,
            provenance: Some("bundled".to_owned()),
        };
        self.insert_with_precedence(entry.clone(), manifest)?;
        Ok(entry)
    }

    /// Scan all immediate subdirectories of `themes_root` containing a `theme.json`.
    pub fn discover_directory(&mut self, themes_root: &Path, scope: ThemeInstallScope) -> usize {
        if !themes_root.is_dir() {
            return 0;
        }
        let Ok(rd) = fs::read_dir(themes_root) else {
            return 0;
        };
        let mut subdirs: Vec<PathBuf> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir() && p.join("theme.json").is_file())
            .collect();
        subdirs.sort();
        let mut registered = 0;
        for dir in subdirs {
            if self.register_package_dir(&dir, scope).is_ok() {
                registered += 1;
            }
        }
        registered
    }

    /// Validate and register one theme package directory (`theme.json`, optional `compilation/theme-ir.json`,
    /// optional `theme.style.css`, `assets/*`, and `shaders/sources/*.wgsl`).
    pub fn register_package_dir(
        &mut self,
        package_dir: &Path,
        scope: ThemeInstallScope,
    ) -> Result<ThemeCatalogEntry, String> {
        let canonical_root = fs::canonicalize(package_dir).map_err(|e| {
            format!(
                "Failed resolving package dir '{}': {e}",
                package_dir.display()
            )
        })?;
        if !canonical_root.is_dir() {
            return Err(format!(
                "Theme package '{}' is not a directory.",
                package_dir.display()
            ));
        }

        let theme_json_path = canonical_root.join("theme.json");
        let theme_bytes = read_bounded_bytes(&theme_json_path, MAX_THEME_RESOURCE_BYTES)?;
        let theme_text = String::from_utf8(theme_bytes.clone())
            .map_err(|e| format!("theme.json is not valid UTF-8: {e}"))?;
        let manifest = ThemeManifest::parse_json(&theme_text).map_err(|e| e.to_string())?;

        let mut validation_errors = Vec::new();
        if let Err(e) = manifest.validate() {
            validation_errors.push(e.to_string());
        }

        let mut resources = ThemeResourceAvailability::default();
        let mut digest_inputs: Vec<(String, Vec<u8>)> = vec![("theme.json".into(), theme_bytes)];
        let mut total_bytes = digest_inputs[0].1.len() as u64;

        let mut parsed_ir: Option<ThemeIr> = None;
        let ir_path = canonical_root.join("compilation").join("theme-ir.json");
        if ir_path.exists() {
            resources.has_theme_ir = true;
            match read_bounded_bytes(&ir_path, MAX_THEME_RESOURCE_BYTES) {
                Ok(ir_bytes) => {
                    total_bytes += ir_bytes.len() as u64;
                    digest_inputs.push(("compilation/theme-ir.json".into(), ir_bytes.clone()));
                    match serde_json::from_slice::<ThemeIr>(&ir_bytes) {
                        Ok(ir) => {
                            if let Err(err) = ir.validate() {
                                resources.resource_errors.push(err);
                            } else {
                                parsed_ir = Some(ir);
                            }
                        }
                        Err(err) => {
                            resources
                                .resource_errors
                                .push(format!("Invalid compilation/theme-ir.json: {err}"));
                        }
                    }
                }
                Err(err) => resources.resource_errors.push(err),
            }
        }

        let css_path = canonical_root.join("theme.style.css");
        if css_path.is_file() {
            resources.has_stylesheet = true;
            match read_bounded_bytes(&css_path, MAX_THEME_RESOURCE_BYTES) {
                Ok(css_bytes) => {
                    total_bytes += css_bytes.len() as u64;
                    digest_inputs.push(("theme.style.css".into(), css_bytes));
                }
                Err(err) => resources.resource_errors.push(err),
            }
        }

        // Validate manifest asset declarations safely against traversal and missing files when compiled.
        let mut verified_asset_paths = BTreeSet::new();
        for asset in &manifest.assets {
            if let Err(err) = validate_safe_relative_path(&canonical_root, &asset.path) {
                resources
                    .resource_errors
                    .push(format!("Unsafe asset path '{}': {err}", asset.path));
                continue;
            }
            match validate_safe_relative_path(&canonical_root, &asset.path) {
                Ok(resolved_path) => {
                    if !resolved_path.is_file() {
                        resources.resource_errors.push(format!(
                            "Missing declared asset '{}' at {}",
                            asset.id, asset.path
                        ));
                    } else if let Ok(bytes) =
                        read_bounded_bytes(&resolved_path, MAX_THEME_RESOURCE_BYTES)
                    {
                        total_bytes += bytes.len() as u64;
                        verified_asset_paths.insert(asset.path.clone());
                        digest_inputs.push((asset.path.clone(), bytes));
                    }
                }
                Err(err) => resources.resource_errors.push(err),
            }
        }

        // Count extra assets in assets/ not listed in manifest (e.g. direct ThemeIr texture/SVG files)
        let assets_dir = canonical_root.join("assets");
        let mut extra_asset_count = 0usize;
        if assets_dir.is_dir()
            && let Ok(entries) = fs::read_dir(&assets_dir)
        {
            let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
            paths.sort();
            for p in paths {
                if p.is_file() {
                    let rel = format!(
                        "assets/{}",
                        p.file_name().unwrap_or_default().to_string_lossy()
                    );
                    if !verified_asset_paths.contains(&rel)
                        && let Ok(bytes) = read_bounded_bytes(&p, MAX_THEME_RESOURCE_BYTES)
                    {
                        total_bytes += bytes.len() as u64;
                        extra_asset_count += 1;
                        digest_inputs.push((rel, bytes));
                    }
                }
            }
        }
        resources.asset_count = verified_asset_paths.len() + extra_asset_count;

        let shader_dir = canonical_root.join("shaders").join("sources");
        if shader_dir.is_dir()
            && let Ok(entries) = fs::read_dir(&shader_dir)
        {
            let mut paths: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
            paths.sort();
            for p in paths {
                if p.is_file() && p.extension().and_then(|e| e.to_str()) == Some("wgsl") {
                    match read_bounded_bytes(&p, MAX_THEME_RESOURCE_BYTES) {
                        Ok(bytes) => {
                            total_bytes += bytes.len() as u64;
                            resources.shader_count += 1;
                            let rel = format!(
                                "shaders/sources/{}",
                                p.file_name().unwrap_or_default().to_string_lossy()
                            );
                            digest_inputs.push((rel, bytes));
                        }
                        Err(err) => resources.resource_errors.push(err),
                    }
                }
            }
        }

        if total_bytes > MAX_THEME_PACKAGE_BYTES {
            resources.resource_errors.push(format!(
                "Theme package exceeds {MAX_THEME_PACKAGE_BYTES} byte budget ({total_bytes} bytes)."
            ));
        }

        let mut renderer_requirements = BTreeSet::new();
        if let Some(ref ir) = parsed_ir {
            for comp in ir.components.values() {
                for layer in &comp.layers {
                    if let Some(ref mid) = layer.material_id
                        && let Some(mat) = ir.materials.get(mid)
                    {
                        for req in &mat.required_capabilities {
                            renderer_requirements.insert(req.clone());
                        }
                        if matches!(mat.material, MaterialKind::Shader { .. }) {
                            renderer_requirements.insert("render.shader.wgsl".to_owned());
                        }
                    }
                    if layer.method == RenderingMethod::Shader {
                        renderer_requirements.insert("render.shader.wgsl".to_owned());
                    }
                }
            }
        }

        resources.is_compiled = parsed_ir.is_some() && resources.resource_errors.is_empty();

        // Distinguish valid legacy packages from broken compiled packages cleanly:
        let validation_error = if !validation_errors.is_empty() {
            Some(validation_errors.join("; "))
        } else if !resources.resource_errors.is_empty() {
            Some(resources.resource_errors.join("; "))
        } else {
            None
        };
        let compatible = validation_error.is_none();

        digest_inputs.sort_by(|a, b| a.0.cmp(&b.0));
        let mut digest_stream = Vec::new();
        for (name, bytes) in digest_inputs {
            digest_stream.extend_from_slice(name.as_bytes());
            digest_stream.push(0);
            digest_stream.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
            digest_stream.extend_from_slice(&bytes);
        }
        let content_sha256 = sha256_hex(&digest_stream);

        let name = display_package_name(&manifest.metadata.name);
        let default_variant = choose_default_variant(&manifest, parsed_ir.as_ref());
        let variants = build_variant_entries(&manifest, name, parsed_ir.as_ref());

        let entry = ThemeCatalogEntry {
            package_id: manifest.id.clone(),
            name: name.to_owned(),
            version: manifest.metadata.version.clone(),
            source: ThemePackageSource::Directory {
                root: canonical_root.clone(),
            },
            scope,
            content_sha256,
            variants,
            default_variant,
            resources,
            renderer_requirements: renderer_requirements.into_iter().collect(),
            compatible,
            validation_error,
            provenance: parsed_ir
                .as_ref()
                .map(|ir| ir.source_sha256.clone())
                .or_else(|| Some(manifest.metadata.license.clone())),
        };

        self.insert_with_precedence(entry.clone(), manifest)?;
        Ok(entry)
    }

    /// Re-scan and re-hash a directory-backed package in place (used for live reload cache invalidation).
    pub fn refresh_package(&mut self, package_id: &str) -> Result<ThemeCatalogEntry, String> {
        let Some(existing) = self.entries.get(package_id).cloned() else {
            return Err(format!("Unknown theme package '{package_id}'."));
        };
        let Some(dir) = existing.source.directory() else {
            return Ok(existing);
        };
        let scope = existing.scope;
        self.register_package_dir(dir, scope)
    }

    fn insert_with_precedence(
        &mut self,
        entry: ThemeCatalogEntry,
        manifest: ThemeManifest,
    ) -> Result<(), String> {
        if let Some(existing) = self.entries.get(&entry.package_id) {
            if entry.scope < existing.scope {
                self.conflicts.push(ThemePackageConflict {
                    package_id: entry.package_id.clone(),
                    winner_source: existing.source.label(),
                    shadowed_source: entry.source.label(),
                });
                return Ok(());
            }
            if existing.source != entry.source {
                self.conflicts.push(ThemePackageConflict {
                    package_id: entry.package_id.clone(),
                    winner_source: entry.source.label(),
                    shadowed_source: existing.source.label(),
                });
            }
        }
        self.manifests.insert(entry.package_id.clone(), manifest);
        self.entries.insert(entry.package_id.clone(), entry);
        Ok(())
    }
}

/// Validate a relative asset/shader path strictly stays inside `package_root` after canonicalization.
pub fn validate_safe_relative_path(package_root: &Path, relative: &str) -> Result<PathBuf, String> {
    if relative.contains('\0') {
        return Err(format!("Path '{relative}' contains NUL byte."));
    }
    let rel_path = Path::new(relative);
    if rel_path.is_absolute() {
        return Err(format!(
            "Absolute path '{relative}' is forbidden in theme packages."
        ));
    }
    for comp in rel_path.components() {
        match comp {
            Component::Normal(_) | Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(format!(
                    "Path traversal or root component forbidden in '{relative}'."
                ));
            }
        }
    }
    let canon_root = fs::canonicalize(package_root).map_err(|e| {
        format!(
            "Cannot canonicalize package root '{}': {e}",
            package_root.display()
        )
    })?;
    let joined = canon_root.join(rel_path);
    if joined.exists() {
        let canon_target = fs::canonicalize(&joined)
            .map_err(|e| format!("Cannot canonicalize resource '{}': {e}", relative))?;
        if !canon_target.starts_with(&canon_root) {
            return Err(format!(
                "Symlink/path escape blocked for '{relative}' outside '{}'.",
                canon_root.display()
            ));
        }
        Ok(canon_target)
    } else {
        Ok(joined)
    }
}

fn read_bounded_bytes(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    let meta = fs::metadata(path).map_err(|e| format!("Cannot stat '{}': {e}", path.display()))?;
    if meta.len() > limit {
        return Err(format!(
            "File '{}' ({} bytes) exceeds {limit} byte budget.",
            path.display(),
            meta.len()
        ));
    }
    fs::read(path).map_err(|e| format!("Failed reading '{}': {e}", path.display()))
}

fn display_package_name(raw: &str) -> &str {
    raw.strip_prefix("DoofusDock ").unwrap_or(raw)
}

fn build_variant_entries(
    manifest: &ThemeManifest,
    package_display: &str,
    ir: Option<&ThemeIr>,
) -> Vec<ThemeVariantEntry> {
    manifest
        .variants
        .iter()
        .map(|(variant_id, layer)| {
            let inferred_dark_surface = infer_variant_is_dark(manifest, variant_id, ir);
            let var_label = match variant_id.as_str() {
                "high_contrast" => "High contrast".to_owned(),
                "light" => "Light".to_owned(),
                "dark" => "Dark".to_owned(),
                other => {
                    let trimmed = layer.label.trim();
                    if trimmed.is_empty() {
                        other.to_owned()
                    } else {
                        trimmed.to_owned()
                    }
                }
            };
            ThemeVariantEntry {
                variant_id: variant_id.clone(),
                full_id: format!("{}/{variant_id}", manifest.id),
                label: format!("{package_display} · {var_label}"),
                inferred_dark_surface,
            }
        })
        .collect()
}

/// Choose the most visually faithful default variant using surface luminance rather than alphabetical key order.
pub fn choose_default_variant(manifest: &ThemeManifest, ir: Option<&ThemeIr>) -> String {
    if let Some(surface_lum) = compiled_ir_surface_luminance(ir) {
        if surface_lum >= 0.35 && manifest.variants.contains_key("light") {
            return "light".to_owned();
        }
        if surface_lum < 0.35 && manifest.variants.contains_key("dark") {
            return "dark".to_owned();
        }
    }
    if let Some(ThemeValue::Color(hex)) = manifest
        .tokens
        .get("color.surface.panel")
        .or_else(|| manifest.tokens.get("color.surface.base"))
        && let Some(lum) = hex_relative_luminance(hex)
    {
        if lum >= 0.35 && manifest.variants.contains_key("light") {
            return "light".to_owned();
        }
        if lum < 0.35 && manifest.variants.contains_key("dark") {
            return "dark".to_owned();
        }
    }
    if manifest.variants.contains_key("dark") {
        "dark".to_owned()
    } else if manifest.variants.contains_key("light") {
        "light".to_owned()
    } else {
        manifest
            .variants
            .keys()
            .next()
            .cloned()
            .unwrap_or_else(|| "dark".to_owned())
    }
}

fn infer_variant_is_dark(manifest: &ThemeManifest, variant_id: &str, ir: Option<&ThemeIr>) -> bool {
    if variant_id != "high_contrast"
        && let Some(ir_lum) = compiled_ir_surface_luminance(ir)
    {
        return ir_lum < 0.35;
    }
    let variant_hex = manifest
        .variants
        .get(variant_id)
        .and_then(|v| {
            v.tokens
                .get("color.surface.panel")
                .or_else(|| v.tokens.get("color.surface.base"))
        })
        .or_else(|| {
            manifest
                .tokens
                .get("color.surface.panel")
                .or_else(|| manifest.tokens.get("color.surface.base"))
        });
    if let Some(ThemeValue::Color(hex)) = variant_hex
        && let Some(lum) = hex_relative_luminance(hex)
    {
        return lum < 0.35;
    }
    variant_id == "dark" || variant_id == "high_contrast"
}

/// Inspect representative compiled surface hex color for a specific component/state
/// (checking `state_layers[state]` first, then base `layers`, following `fallback_material_id`).
pub fn compiled_component_surface_hex(
    ir: &ThemeIr,
    component_id: &str,
    state: Option<&str>,
) -> Option<String> {
    let comp = ir.components.get(component_id)?;
    let extract_from_layers = |layers: &[crate::GraphicalLayer]| -> Option<String> {
        for layer in layers {
            let Some(mat_id) = layer.material_id.as_deref() else {
                continue;
            };
            let Some(mat) = ir.materials.get(mat_id) else {
                continue;
            };
            if let Some(hex) = material_representative_hex(&mat.material).or_else(|| {
                mat.fallback_material_id
                    .as_deref()
                    .and_then(|fb| ir.materials.get(fb))
                    .and_then(|fb| material_representative_hex(&fb.material))
            }) {
                return Some(hex);
            }
        }
        None
    };
    if let Some(st) = state
        && let Some(st_layers) = comp.state_layers.get(st)
        && let Some(hex) = extract_from_layers(st_layers)
    {
        return Some(hex);
    }
    extract_from_layers(&comp.layers)
}

/// Inspect representative compiled surface hex color from `ThemeIr` (`panel` or `window`).
pub fn compiled_ir_surface_hex(ir: Option<&ThemeIr>) -> Option<String> {
    let ir = ir?;
    for comp_name in ["panel", "window", "toolbar"] {
        if let Some(hex) = compiled_component_surface_hex(ir, comp_name, None) {
            return Some(hex);
        }
    }
    None
}

/// Inspect representative compiled surface fill luminance from `ThemeIr` (`panel` or `window`).
pub fn compiled_ir_surface_luminance(ir: Option<&ThemeIr>) -> Option<f32> {
    compiled_ir_surface_hex(ir).and_then(|hex| hex_relative_luminance(&hex))
}

fn material_representative_hex(material: &MaterialKind) -> Option<String> {
    match material {
        MaterialKind::Flat { color } => Some(color.clone()),
        MaterialKind::LinearGradient { stops, .. } | MaterialKind::RadialGradient { stops, .. } => {
            stops.first().map(|(_, hex)| hex.clone())
        }
        MaterialKind::ProceduralPattern { primary_color, .. } => Some(primary_color.clone()),
        MaterialKind::Shader { fallback_color, .. } => Some(fallback_color.clone()),
        MaterialKind::ProceduralSurface { spec, .. } => Some(spec.base_color.clone()),
        MaterialKind::Texture { .. } => None,
    }
}

/// Parse `#RRGGBB` / `#RRGGBBAA` and return WCAG relative luminance (`0.0..=1.0`).
pub fn hex_relative_luminance(hex: &str) -> Option<f32> {
    let h = hex.trim().strip_prefix('#')?;
    if h.len() != 6 && h.len() != 8 {
        return None;
    }
    let r = u8::from_str_radix(&h[0..2], 16).ok()?;
    let g = u8::from_str_radix(&h[2..4], 16).ok()?;
    let b = u8::from_str_radix(&h[4..6], 16).ok()?;
    Some(rgb_relative_luminance(r, g, b))
}

/// WCAG 2.1 relative luminance from 8-bit sRGB channels.
pub fn rgb_relative_luminance(r: u8, g: u8, b: u8) -> f32 {
    let lin = |c: u8| {
        let s = c as f32 / 255.0;
        if s <= 0.03928 {
            s / 12.92
        } else {
            ((s + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_temp_dir(name: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("doofus-catalog-{name}-{nanos}"));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn path_traversal_validator_rejects_parent_and_absolute_paths() {
        let dir = unique_temp_dir("traversal");
        assert!(validate_safe_relative_path(&dir, "../escape.png").is_err());
        assert!(validate_safe_relative_path(&dir, "assets/../../secret.png").is_err());
        assert!(validate_safe_relative_path(&dir, "assets/tile.png\0").is_err());
        assert!(validate_safe_relative_path(&dir, "assets/tile.png").is_ok());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn luminance_helper_distinguishes_alabaster_ceramic_from_dark_slate() {
        let alabaster = hex_relative_luminance("#FAF7F1").unwrap();
        let slate = hex_relative_luminance("#1E2228").unwrap();
        assert!(alabaster > 0.9);
        assert!(slate < 0.05);
    }
}
