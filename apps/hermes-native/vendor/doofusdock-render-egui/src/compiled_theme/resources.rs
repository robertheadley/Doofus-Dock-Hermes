//! Compiled theme package loading, asset decoding, and bounded GPU/CPU resource caches.

use crate::naga_eval::CompiledWgslFragment;
use crate::themed_widgets::{ThemeCoverageReport, ThemeCoverageTracker};
use doofusdock_core::{
    MAX_THEME_RESOURCE_BYTES, ThemeIr, ThemeManifest, TypographyRoleSpec,
    validate_safe_relative_path,
};
use egui::{ColorImage, TextureHandle, TextureOptions};
use image::RgbaImage;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::Path;

pub(super) const MAX_SURFACE_DIM: u32 = 256;
const MAX_TEXTURE_CACHE_ENTRIES: usize = 256;
const MAX_ANIMATED_TEXTURE_SLOTS: usize = 128;

/// Truthful reporting of which backend actually evaluated shader materials.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShaderExecutionBackend {
    #[default]
    Unavailable,
    CpuNagaFallback,
    WgpuOffscreen,
}

/// Observable telemetry proving which rendering backends, materials, assets,
/// and shaders were actually executed (never silently substituted).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenderExecutionReport {
    pub layers_painted: usize,
    pub non_rect_contours_painted: usize,
    pub linear_gradients_painted: usize,
    pub radial_gradients_painted: usize,
    pub procedural_patterns_painted: usize,
    pub texture_layers_painted: usize,
    pub nine_slice_layers_painted: usize,
    pub svg_layers_painted: usize,
    pub shader_layers_executed: usize,
    pub shader_fallbacks: usize,
    pub shadow_layers_painted: usize,
    pub bevel_layers_painted: usize,
    pub text_slots_painted: usize,
    pub shader_backend_used: ShaderExecutionBackend,
    pub texture_cache_hits: usize,
    pub texture_cache_misses: usize,
    #[serde(default)]
    pub animated_slot_in_place_updates: usize,
    pub shader_module_cache_hits: usize,
    pub shader_module_cache_misses: usize,
    pub consumed_materials: BTreeSet<String>,
    pub consumed_assets: BTreeSet<String>,
    pub consumed_shaders: BTreeSet<String>,
}

/// Loaded compiled theme resources (IR, raw PNG/SVG assets, WGSL shaders, and GPU/CPU texture cache).
pub struct CompiledThemeResources {
    pub ir: ThemeIr,
    pub assets: BTreeMap<String, Vec<u8>>,
    pub shaders: BTreeMap<String, String>,
    pub shaders_enabled: bool,
    pub animation_tick: u64,
    pub coverage: ThemeCoverageTracker,
    decoded_images: HashMap<String, RgbaImage>,
    pub(super) texture_cache: HashMap<u64, TextureHandle>,
    pub(super) animated_texture_slots: HashMap<u64, (u64, TextureHandle)>,
    pub(super) shader_cache: HashMap<u64, CompiledWgslFragment>,
    #[cfg(feature = "wgpu-shaders")]
    pub(super) wgpu_backend: Option<crate::wgpu_shader::WgpuShaderBackend>,
}

impl CompiledThemeResources {
    pub fn from_in_memory(
        ir: ThemeIr,
        assets: BTreeMap<String, Vec<u8>>,
        shaders: BTreeMap<String, String>,
    ) -> Self {
        let theme_id = ir.theme_id.clone();
        Self {
            ir,
            assets,
            shaders,
            shaders_enabled: true,
            animation_tick: 0,
            coverage: ThemeCoverageTracker::new(Some(theme_id)),
            decoded_images: HashMap::new(),
            texture_cache: HashMap::new(),
            animated_texture_slots: HashMap::new(),
            shader_cache: HashMap::new(),
            #[cfg(feature = "wgpu-shaders")]
            wgpu_backend: None,
        }
    }

    #[cfg(feature = "wgpu-shaders")]
    pub fn with_wgpu_backend(mut self, backend: crate::wgpu_shader::WgpuShaderBackend) -> Self {
        self.wgpu_backend = Some(backend);
        self
    }

    pub fn has_wgpu_backend(&self) -> bool {
        #[cfg(feature = "wgpu-shaders")]
        {
            self.wgpu_backend.is_some()
        }
        #[cfg(not(feature = "wgpu-shaders"))]
        {
            false
        }
    }

    pub fn begin_frame_coverage(&mut self) {
        self.coverage.begin_frame();
    }

    pub fn finalize_coverage_report(&self) -> ThemeCoverageReport {
        self.coverage.snapshot()
    }

    pub fn resolve_typography_role(&self, role_name: &str) -> Option<&TypographyRoleSpec> {
        self.ir.typography_roles.get(role_name)
    }

    pub fn texture_cache_len(&self) -> usize {
        self.texture_cache.len() + self.animated_texture_slots.len()
    }

    pub fn static_texture_cache_count(&self) -> usize {
        self.texture_cache.len()
    }

    pub fn animated_texture_slot_count(&self) -> usize {
        self.animated_texture_slots.len()
    }

    pub fn shader_cache_len(&self) -> usize {
        self.shader_cache.len()
    }

    /// Load a compiled theme package directory (`compilation/theme-ir.json`, `theme.json`,
    /// `assets/*`, and `shaders/sources/*.wgsl`). Returns `Ok(None)` cleanly for valid legacy
    /// token/manifest-only packages that have no `compilation/theme-ir.json`, and `Err` when a
    /// compiled package fails validation, budget, or path-safety checks.
    pub fn try_load_from_package_dir(dir: &Path) -> Result<Option<Self>, String> {
        let ir_path = dir.join("compilation").join("theme-ir.json");
        if !ir_path.exists() {
            return Ok(None);
        }
        let ir_meta = fs::metadata(&ir_path)
            .map_err(|e| format!("Failed inspecting compilation/theme-ir.json: {e}"))?;
        if ir_meta.len() > MAX_THEME_RESOURCE_BYTES {
            return Err("compilation/theme-ir.json exceeds size budget.".into());
        }
        let ir_bytes = fs::read_to_string(&ir_path)
            .map_err(|e| format!("Failed reading compilation/theme-ir.json: {e}"))?;
        let ir: ThemeIr =
            serde_json::from_str(&ir_bytes).map_err(|e| format!("Invalid theme-ir.json: {e}"))?;
        ir.validate()?;

        let mut assets = BTreeMap::new();
        let manifest_path = dir.join("theme.json");
        if manifest_path.exists() {
            let manifest_text = fs::read_to_string(&manifest_path)
                .map_err(|e| format!("Failed reading theme.json: {e}"))?;
            let manifest = ThemeManifest::parse_json(&manifest_text)
                .map_err(|e| format!("Invalid theme.json: {e}"))?;
            for asset in &manifest.assets {
                let safe_path = validate_safe_relative_path(dir, &asset.path)?;
                let meta = fs::metadata(&safe_path).map_err(|e| {
                    format!(
                        "Declared asset '{}' at '{}' missing: {e}",
                        asset.id, asset.path
                    )
                })?;
                if meta.len() > MAX_THEME_RESOURCE_BYTES {
                    return Err(format!("Asset '{}' exceeds size budget.", asset.id));
                }
                let bytes = fs::read(&safe_path)
                    .map_err(|e| format!("Failed reading asset '{}': {e}", asset.id))?;
                assets.insert(asset.id.clone(), bytes);
            }
        }
        // Scan assets/ for any extra assets referenced directly in ThemeIr layers/materials.
        let assets_dir = dir.join("assets");
        if assets_dir.is_dir() {
            let entries =
                fs::read_dir(&assets_dir).map_err(|e| format!("Failed reading assets/: {e}"))?;
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file()
                    && let Some(stem) = p.file_stem().and_then(|s| s.to_str())
                    && !assets.contains_key(stem)
                {
                    let name = p.file_name().unwrap_or_default().to_string_lossy();
                    let rel = format!("assets/{name}");
                    let safe_path = validate_safe_relative_path(dir, &rel)?;
                    let bytes = fs::read(&safe_path)
                        .map_err(|e| format!("Failed reading asset '{stem}': {e}"))?;
                    assets.insert(stem.to_owned(), bytes);
                }
            }
        }

        let mut shaders = BTreeMap::new();
        let shader_dir = dir.join("shaders").join("sources");
        if shader_dir.is_dir() {
            let entries = fs::read_dir(&shader_dir)
                .map_err(|e| format!("Failed reading shaders/sources/: {e}"))?;
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().and_then(|e| e.to_str()) == Some("wgsl")
                    && let Some(stem) = p.file_stem().and_then(|s| s.to_str())
                {
                    let name = p.file_name().unwrap_or_default().to_string_lossy();
                    let rel = format!("shaders/sources/{name}");
                    let safe_path = validate_safe_relative_path(dir, &rel)?;
                    let src = fs::read_to_string(&safe_path)
                        .map_err(|e| format!("Failed reading shader '{stem}': {e}"))?;
                    shaders.insert(stem.to_owned(), src);
                }
            }
        }

        Ok(Some(Self::from_in_memory(ir, assets, shaders)))
    }

    /// Load a compiled theme package directory (`compilation/theme-ir.json`, `theme.json`,
    /// `assets/*`, and `shaders/sources/*.wgsl`).
    pub fn from_package_dir(dir: &Path) -> Result<Self, String> {
        Self::try_load_from_package_dir(dir)?.ok_or_else(|| {
            format!(
                "Failed reading compilation/theme-ir.json in '{}'",
                dir.display()
            )
        })
    }

    pub fn has_component(&self, component_id: &str) -> bool {
        self.ir.components.contains_key(component_id)
    }

    pub fn clear_texture_cache(&mut self) {
        self.texture_cache.clear();
        self.animated_texture_slots.clear();
    }

    pub(super) fn decode_png_asset(&mut self, asset_id: &str) -> Result<RgbaImage, String> {
        if let Some(cached) = self.decoded_images.get(asset_id) {
            return Ok(cached.clone());
        }
        let bytes = self
            .assets
            .get(asset_id)
            .ok_or_else(|| format!("Asset '{asset_id}' not loaded."))?;
        let img = image::load_from_memory(bytes)
            .map_err(|e| format!("Failed decoding PNG asset '{asset_id}': {e}"))?
            .to_rgba8();
        self.decoded_images.insert(asset_id.to_owned(), img.clone());
        Ok(img)
    }

    pub(super) fn get_or_upload_texture(
        &mut self,
        ctx: &egui::Context,
        key: u64,
        name: &str,
        image: ColorImage,
        nearest: bool,
    ) -> TextureHandle {
        if let Some(existing) = self.texture_cache.get(&key) {
            return existing.clone();
        }
        if self.texture_cache.len() >= MAX_TEXTURE_CACHE_ENTRIES {
            self.texture_cache.clear();
        }
        let opts = if nearest {
            TextureOptions::NEAREST
        } else {
            TextureOptions::LINEAR
        };
        let handle = ctx.load_texture(name, image, opts);
        self.texture_cache.insert(key, handle.clone());
        handle
    }

    pub(super) fn get_animated_slot(&self, slot_key: u64, tick: u64) -> Option<TextureHandle> {
        self.animated_texture_slots
            .get(&slot_key)
            .and_then(|(last_tick, handle)| (*last_tick == tick).then(|| handle.clone()))
    }

    pub(super) fn upsert_animated_slot(
        &mut self,
        ctx: &egui::Context,
        slot_key: u64,
        tick: u64,
        name: &str,
        image: ColorImage,
        nearest: bool,
    ) -> (TextureHandle, bool) {
        let opts = if nearest {
            TextureOptions::NEAREST
        } else {
            TextureOptions::LINEAR
        };
        if let Some((stored_tick, existing)) = self.animated_texture_slots.get_mut(&slot_key) {
            existing.set(image, opts);
            *stored_tick = tick;
            return (existing.clone(), true);
        }
        if self.animated_texture_slots.len() >= MAX_ANIMATED_TEXTURE_SLOTS {
            self.animated_texture_slots.clear();
        }
        let handle = ctx.load_texture(name, image, opts);
        self.animated_texture_slots
            .insert(slot_key, (tick, handle.clone()));
        (handle, false)
    }
}
