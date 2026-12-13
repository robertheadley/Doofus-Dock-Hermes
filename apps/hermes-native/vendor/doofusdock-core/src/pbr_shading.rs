//! Toolkit-independent 2.5D Physically Based Rendering (PBR) shading engine,
//! procedural studio reflection environments, equirectangular IBL, controlled live
//! interface reflections, and optical glass refraction.
//!
//! Pure math & color-pipeline module with zero GUI, GPU, or image-decoding dependencies.

use crate::lighting::{
    LightKind, LightSourceSpec, LightingEnvironment, MaterialShadingMode, MaterialShadingTier,
    ProceduralMaterialSpec, parse_hex_rgb_f32,
};
use crate::procedural_texture::{evaluate_procedural_texture, perturb_normal_from_height};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_IBL_WIDTH: u32 = 512;
pub const MAX_IBL_HEIGHT: u32 = 256;

/// Studio reflection environment presets requiring no external assets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StudioEnvironmentPreset {
    #[default]
    StudioSoftbox,
    ChromeStrips,
    WarmBrassHall,
    DarkObsidianRim,
    DaylightHorizon,
    NeonCyberGrid,
}

impl StudioEnvironmentPreset {
    pub const ALL: [Self; 6] = [
        Self::StudioSoftbox,
        Self::ChromeStrips,
        Self::WarmBrassHall,
        Self::DarkObsidianRim,
        Self::DaylightHorizon,
        Self::NeonCyberGrid,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::StudioSoftbox => "Studio Softbox",
            Self::ChromeStrips => "Chrome Strips",
            Self::WarmBrassHall => "Warm Brass Hall",
            Self::DarkObsidianRim => "Dark Obsidian Rim",
            Self::DaylightHorizon => "Daylight Horizon",
            Self::NeonCyberGrid => "Neon Cyber Grid",
        }
    }
}

/// Source selection for environment reflections (progressive fidelity tiers).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EnvironmentReflectionMode {
    #[default]
    ProceduralStudio,
    ImageBasedEquirect,
    LiveCompositor,
}

/// Environment illumination & reflection configuration inside `LightingEnvironment`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EnvironmentLightingSpec {
    #[serde(default)]
    pub preset: StudioEnvironmentPreset,
    #[serde(default)]
    pub mode: EnvironmentReflectionMode,
    #[serde(default)]
    pub rotation_deg: f32,
    #[serde(default = "default_one")]
    pub intensity: f32,
    #[serde(default)]
    pub exposure: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ibl_asset_id: Option<String>,
    #[serde(default)]
    pub fallback_preset: StudioEnvironmentPreset,
}

fn default_one() -> f32 {
    1.0
}

impl Default for EnvironmentLightingSpec {
    fn default() -> Self {
        Self {
            preset: StudioEnvironmentPreset::StudioSoftbox,
            mode: EnvironmentReflectionMode::ProceduralStudio,
            rotation_deg: 0.0,
            intensity: 1.0,
            exposure: 0.0,
            ibl_asset_id: None,
            fallback_preset: StudioEnvironmentPreset::StudioSoftbox,
        }
    }
}

impl EnvironmentLightingSpec {
    pub fn validate(&self) -> Result<(), String> {
        if !self.rotation_deg.is_finite()
            || !self.intensity.is_finite()
            || !(0.0..=8.0).contains(&self.intensity)
            || !self.exposure.is_finite()
            || !(-8.0..=8.0).contains(&self.exposure)
        {
            return Err("EnvironmentLightingSpec has out-of-range or nonfinite values".into());
        }
        Ok(())
    }
}

/// Controlled live interface reflection declaration referencing an app-owned surface ID.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LiveReflectionSourceSpec {
    pub source_surface_id: String,
    #[serde(default = "default_distortion")]
    pub distortion_strength: f32,
    #[serde(default = "default_attenuation")]
    pub attenuation: f32,
    #[serde(default = "default_blur_scale")]
    pub roughness_blur_scale: f32,
    #[serde(default = "default_fresnel_min")]
    pub fresnel_min: f32,
    #[serde(default = "default_true")]
    pub clip_to_sdf: bool,
    #[serde(default = "default_true")]
    pub fallback_to_env: bool,
}

fn default_distortion() -> f32 {
    0.15
}
fn default_attenuation() -> f32 {
    0.7
}
fn default_blur_scale() -> f32 {
    10.0
}
fn default_fresnel_min() -> f32 {
    0.08
}
fn default_true() -> bool {
    true
}

impl Default for LiveReflectionSourceSpec {
    fn default() -> Self {
        Self {
            source_surface_id: "scene_backdrop".into(),
            distortion_strength: default_distortion(),
            attenuation: default_attenuation(),
            roughness_blur_scale: default_blur_scale(),
            fresnel_min: default_fresnel_min(),
            clip_to_sdf: true,
            fallback_to_env: true,
        }
    }
}

impl LiveReflectionSourceSpec {
    pub fn validate(&self) -> Result<(), String> {
        if self.source_surface_id.trim().is_empty() || self.source_surface_id.len() > 128 {
            return Err(
                "LiveReflectionSourceSpec requires bounded non-empty source_surface_id".into(),
            );
        }
        if !self.distortion_strength.is_finite()
            || !(0.0..=2.0).contains(&self.distortion_strength)
            || !self.attenuation.is_finite()
            || !(0.0..=1.0).contains(&self.attenuation)
            || !self.roughness_blur_scale.is_finite()
            || !(0.0..=64.0).contains(&self.roughness_blur_scale)
            || !self.fresnel_min.is_finite()
            || !(0.0..=1.0).contains(&self.fresnel_min)
        {
            return Err("LiveReflectionSourceSpec has invalid numeric parameters".into());
        }
        Ok(())
    }
}

/// Reject self-referential or cyclic live reflection surface dependency chains.
pub fn validate_reflection_dependencies(edges: &BTreeMap<String, String>) -> Result<(), String> {
    for (surface, target) in edges {
        if surface == target {
            return Err(format!(
                "Live reflection self-dependency forbidden on surface '{surface}'"
            ));
        }
        let mut visited = BTreeSet::new();
        visited.insert(surface.as_str());
        let mut cur = target.as_str();
        while let Some(next) = edges.get(cur) {
            if !visited.insert(next.as_str()) {
                return Err(format!(
                    "Cyclic live reflection dependency detected involving '{surface}' -> '{next}'"
                ));
            }
            cur = next.as_str();
        }
    }
    Ok(())
}

/// Optical glass, refraction, dispersion, and absorption presentation settings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OpticalSpec {
    #[serde(default = "default_transmission")]
    pub transmission: f32,
    #[serde(default = "default_ior")]
    pub ior: f32,
    #[serde(default = "default_dispersion")]
    pub dispersion_strength: f32,
    #[serde(default = "default_refraction_str")]
    pub refraction_strength: f32,
    #[serde(default = "default_backdrop_blur")]
    pub backdrop_blur_px: f32,
    #[serde(default = "default_white")]
    pub absorption_color: String,
    #[serde(default = "default_absorption_density")]
    pub absorption_density: f32,
    #[serde(default = "default_edge_hl")]
    pub edge_highlight_strength: f32,
    #[serde(default)]
    pub liquid_glass_curvature: f32,
}

fn default_transmission() -> f32 {
    0.75
}
fn default_ior() -> f32 {
    1.52
}
fn default_dispersion() -> f32 {
    0.12
}
fn default_refraction_str() -> f32 {
    12.0
}
fn default_backdrop_blur() -> f32 {
    6.0
}
fn default_white() -> String {
    "#EAF6FF".into()
}
fn default_absorption_density() -> f32 {
    0.15
}
fn default_edge_hl() -> f32 {
    0.45
}

impl Default for OpticalSpec {
    fn default() -> Self {
        Self {
            transmission: default_transmission(),
            ior: default_ior(),
            dispersion_strength: default_dispersion(),
            refraction_strength: default_refraction_str(),
            backdrop_blur_px: default_backdrop_blur(),
            absorption_color: default_white(),
            absorption_density: default_absorption_density(),
            edge_highlight_strength: default_edge_hl(),
            liquid_glass_curvature: 0.25,
        }
    }
}

impl OpticalSpec {
    pub fn validate(&self) -> Result<(), String> {
        if !self.transmission.is_finite()
            || !(0.0..=1.0).contains(&self.transmission)
            || !self.ior.is_finite()
            || !(1.0..=2.6).contains(&self.ior)
            || !self.dispersion_strength.is_finite()
            || !(0.0..=1.0).contains(&self.dispersion_strength)
            || !self.refraction_strength.is_finite()
            || !(0.0..=64.0).contains(&self.refraction_strength)
            || !self.backdrop_blur_px.is_finite()
            || !(0.0..=128.0).contains(&self.backdrop_blur_px)
            || !self.absorption_density.is_finite()
            || !(0.0..=8.0).contains(&self.absorption_density)
            || !self.edge_highlight_strength.is_finite()
            || !(0.0..=2.0).contains(&self.edge_highlight_strength)
            || !self.liquid_glass_curvature.is_finite()
            || !(0.0..=2.0).contains(&self.liquid_glass_curvature)
        {
            return Err("OpticalSpec has invalid or nonfinite parameters".into());
        }
        Ok(())
    }
}

/// Convert sRGB component `[0..=1]` to linear light.
#[inline]
pub fn srgb_to_linear(c: f32) -> f32 {
    let x = c.clamp(0.0, 1.0);
    if x <= 0.04045 {
        x / 12.92
    } else {
        ((x + 0.055) / 1.055).powf(2.4)
    }
}

/// Convert linear light component `[0..=1]` to sRGB.
#[inline]
pub fn linear_to_srgb(c: f32) -> f32 {
    let x = c.clamp(0.0, 1.0);
    if x <= 0.0031308 {
        x * 12.92
    } else {
        1.055 * x.powf(1.0 / 2.4) - 0.055
    }
}

/// ACES Filmic SDR tonemapper preserving future HDR linear light headroom.
#[inline]
pub fn aces_filmic_tonemap(linear_rgb: [f32; 3], exposure: f32) -> [f32; 3] {
    let exp = 2.0_f32.powf(exposure.clamp(-6.0, 6.0));
    let mut out = [0.0; 3];
    for (i, ch) in linear_rgb.iter().enumerate() {
        let x = (*ch * exp).max(0.0);
        let mapped = (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14);
        out[i] = mapped.clamp(0.0, 1.0);
    }
    out
}

#[inline]
pub fn dielectric_f0_from_ior(ior: f32) -> f32 {
    let clamped = ior.clamp(1.0, 3.0);
    let num = clamped - 1.0;
    let den = clamped + 1.0;
    (num / den) * (num / den)
}

#[inline]
pub fn ggx_ndf(n_dot_h: f32, alpha: f32) -> f32 {
    let a = alpha.clamp(0.002, 1.0);
    let a2 = a * a;
    let denom = n_dot_h * n_dot_h * (a2 - 1.0) + 1.0;
    a2 / (std::f32::consts::PI * denom * denom).max(1e-6)
}

#[inline]
pub fn ggx_ndf_anisotropic(n_dot_h: f32, t_dot_h: f32, b_dot_h: f32, ax: f32, ay: f32) -> f32 {
    let ax_c = ax.clamp(0.005, 1.0);
    let ay_c = ay.clamp(0.005, 1.0);
    let tx = t_dot_h / ax_c;
    let by = b_dot_h / ay_c;
    let d = tx * tx + by * by + n_dot_h * n_dot_h;
    1.0 / (std::f32::consts::PI * ax_c * ay_c * d * d).max(1e-6)
}

#[inline]
pub fn smith_g_ggx(n_dot_v: f32, n_dot_l: f32, alpha: f32) -> f32 {
    let a2 = alpha.clamp(0.002, 1.0).powi(2);
    let gv = n_dot_v + (n_dot_v * n_dot_v * (1.0 - a2) + a2).sqrt();
    let gl = n_dot_l + (n_dot_l * n_dot_l * (1.0 - a2) + a2).sqrt();
    (2.0 * n_dot_v * n_dot_l / (gv * gl).max(1e-5)).clamp(0.0, 1.0)
}

#[inline]
pub fn fresnel_schlick(cos_theta: f32, f0: [f32; 3]) -> [f32; 3] {
    let f = (1.0 - cos_theta.clamp(0.0, 1.0)).powi(5);
    [
        f0[0] + (1.0 - f0[0]) * f,
        f0[1] + (1.0 - f0[1]) * f,
        f0[2] + (1.0 - f0[2]) * f,
    ]
}

#[inline]
pub fn fresnel_schlick_roughness(cos_theta: f32, f0: [f32; 3], roughness: f32) -> [f32; 3] {
    let f = (1.0 - cos_theta.clamp(0.0, 1.0)).powi(5);
    let max_r = 1.0 - roughness.clamp(0.0, 1.0);
    [
        f0[0] + (max_r.max(f0[0]) - f0[0]) * f,
        f0[1] + (max_r.max(f0[1]) - f0[1]) * f,
        f0[2] + (max_r.max(f0[2]) - f0[2]) * f,
    ]
}

/// Charlie microfacet sheen BRDF for velvet, satin, and grazing-angle fabric highlights.
#[inline]
pub fn charlie_sheen_brdf(n_dot_h: f32, n_dot_v: f32, n_dot_l: f32, sheen_roughness: f32) -> f32 {
    let r = sheen_roughness.clamp(0.04, 1.0);
    let inv_r = 1.0 / (r * r);
    let cos2 = (n_dot_h * n_dot_h).clamp(0.0, 1.0);
    let sin2 = (1.0 - cos2).max(1e-5);
    let d = (2.0 + inv_r) * sin2.powf(inv_r * 0.5) / std::f32::consts::TAU;
    let vis = 1.0 / (4.0 * (n_dot_l + n_dot_v - n_dot_l * n_dot_v).max(0.08));
    (d * vis).clamp(0.0, 8.0)
}

/// Thin-film optical interference tint in RGB based on viewing angle and film thickness (nm).
#[inline]
pub fn thin_film_iridescence_rgb(cos_theta: f32, thickness_nm: f32, film_ior: f32) -> [f32; 3] {
    let sin2 = (1.0 - cos_theta.clamp(0.0, 1.0).powi(2)).max(0.0);
    let cos_t = (1.0 - sin2 / (film_ior * film_ior).max(1.0))
        .max(0.05)
        .sqrt();
    let opd = 2.0 * film_ior * thickness_nm.clamp(80.0, 1200.0) * cos_t;
    let wavelengths = [630.0_f32, 532.0, 465.0];
    let mut out = [0.0; 3];
    for (i, wl) in wavelengths.iter().enumerate() {
        let phase = (std::f32::consts::TAU * opd / wl) + std::f32::consts::PI;
        out[i] = 0.5 + 0.5 * phase.cos();
    }
    out
}

/// Clearcoat GGX specular lobe (IOR 1.5 -> F0 = 0.04).
#[inline]
pub fn clearcoat_lobe(
    n_dot_v: f32,
    n_dot_l: f32,
    n_dot_h: f32,
    clearcoat: f32,
    clearcoat_roughness: f32,
) -> f32 {
    if clearcoat <= 1e-4 {
        return 0.0;
    }
    let a = clearcoat_roughness.clamp(0.04, 1.0).powi(2);
    let d = ggx_ndf(n_dot_h, a);
    let g = smith_g_ggx(n_dot_v, n_dot_l, a);
    let f = 0.04 + 0.96 * (1.0 - n_dot_h.clamp(0.0, 1.0)).powi(5);
    (clearcoat.clamp(0.0, 1.0) * d * g * f / (4.0 * n_dot_v * n_dot_l).max(0.05)).clamp(0.0, 6.0)
}

/// Sample analytical procedural studio reflection environment without external assets.
pub fn sample_studio_environment(
    reflect_dir: [f32; 3],
    roughness: f32,
    spec: &EnvironmentLightingSpec,
) -> [f32; 3] {
    let ang = spec.rotation_deg.to_radians();
    let (s, c) = ang.sin_cos();
    let rx = reflect_dir[0] * c - reflect_dir[1] * s;
    let ry = reflect_dir[0] * s + reflect_dir[1] * c;
    let rz = reflect_dir[2];

    let az = ry.atan2(rx);
    let elev = rz.clamp(-1.0, 1.0);
    let blur = roughness.clamp(0.0, 1.0);
    let sharpness = (1.0 - blur * 0.85).max(0.08);

    let rgb = match spec.preset {
        StudioEnvironmentPreset::StudioSoftbox => {
            let sky = [0.22, 0.25, 0.30];
            let floor = [0.06, 0.07, 0.09];
            let horizon = (elev * 0.5 + 0.5).clamp(0.0, 1.0);
            let mut col = [
                floor[0] + (sky[0] - floor[0]) * horizon,
                floor[1] + (sky[1] - floor[1]) * horizon,
                floor[2] + (sky[2] - floor[2]) * horizon,
            ];
            // Key softbox top-left & rim strip right
            let box1 = ((-ry * 0.8 - rx * 0.5 + elev * 0.5) * 1.4).clamp(0.0, 1.0);
            let sb1 = box1.powf(2.0 + 10.0 * sharpness);
            let box2 = ((rx * 0.9 + elev * 0.2) * 1.3).clamp(0.0, 1.0);
            let sb2 = box2.powf(2.5 + 14.0 * sharpness);
            for (ch, c_col) in col.iter_mut().enumerate() {
                let warm = [1.05, 1.01, 0.95][ch];
                let cool = [0.78, 0.88, 1.08][ch];
                *c_col += sb1 * 1.45 * warm + sb2 * 0.85 * cool;
            }
            col
        }
        StudioEnvironmentPreset::ChromeStrips => {
            let band = ((az * 4.0 + elev * 2.2).cos() * 0.5 + 0.5).powf(1.5 + 14.0 * sharpness);
            let horizon_band =
                (1.0 - (elev - 0.15).abs() * (2.5 + 6.0 * sharpness)).clamp(0.0, 1.0);
            let base = 0.09 + 0.12 * (elev * 0.5 + 0.5);
            [
                base + band * 1.15 + horizon_band * 0.95,
                base + band * 1.18 + horizon_band * 0.97,
                base + band * 1.24 + horizon_band * 1.02,
            ]
        }
        StudioEnvironmentPreset::WarmBrassHall => {
            let band = ((az * 2.5 - elev * 1.4).sin() * 0.5 + 0.5).powf(1.4 + 8.0 * sharpness);
            let floor = [0.10, 0.07, 0.04];
            let ceil = [0.36, 0.28, 0.18];
            let h = (elev * 0.5 + 0.5).clamp(0.0, 1.0);
            [
                floor[0] + (ceil[0] - floor[0]) * h + band * 1.15,
                floor[1] + (ceil[1] - floor[1]) * h + band * 0.90,
                floor[2] + (ceil[2] - floor[2]) * h + band * 0.55,
            ]
        }
        StudioEnvironmentPreset::DarkObsidianRim => {
            let rim = (1.0 - elev.abs()).powf(1.5 + 6.0 * sharpness);
            let top_glint = (elev.max(0.0) * (-ry).max(0.0)).powf(1.5 + 8.0 * sharpness);
            [
                0.03 + rim * 0.42 + top_glint * 0.95,
                0.04 + rim * 0.48 + top_glint * 0.98,
                0.06 + rim * 0.62 + top_glint * 1.10,
            ]
        }
        StudioEnvironmentPreset::DaylightHorizon => {
            let h = (elev * 0.5 + 0.5).clamp(0.0, 1.0);
            let sky = [0.42, 0.62, 0.92];
            let ground = [0.16, 0.15, 0.14];
            let sun = ((rx * -0.5 - ry * 0.5 + elev * 0.7).max(0.0)).powf(4.0 + 20.0 * sharpness);
            [
                ground[0] + (sky[0] - ground[0]) * h + sun * 1.4,
                ground[1] + (sky[1] - ground[1]) * h + sun * 1.3,
                ground[2] + (sky[2] - ground[2]) * h + sun * 1.1,
            ]
        }
        StudioEnvironmentPreset::NeonCyberGrid => {
            let strip_a = ((rx * 3.0 + elev * 2.0).sin() * 0.5 + 0.5).powf(2.0 + 10.0 * sharpness);
            let strip_b = ((ry * 3.0 - elev * 2.0).cos() * 0.5 + 0.5).powf(2.0 + 10.0 * sharpness);
            [
                0.04 + strip_a * 0.95 + strip_b * 0.15,
                0.05 + strip_a * 0.35 + strip_b * 0.85,
                0.10 + strip_a * 0.85 + strip_b * 1.15,
            ]
        }
    };
    let mult = spec.intensity.clamp(0.0, 8.0) * 2.0_f32.powf(spec.exposure.clamp(-4.0, 4.0));
    [rgb[0] * mult, rgb[1] * mult, rgb[2] * mult]
}

/// Bounded equirectangular image-based environment map with prefiltered roughness mip levels.
#[derive(Clone, Debug, PartialEq)]
pub struct EquirectEnvironmentMap {
    pub width: u32,
    pub height: u32,
    /// Mip levels from sharpness 0 (roughness=0) to coarsest (roughness=1), linear RGB.
    pub mip_levels: Vec<(u32, u32, Vec<[f32; 3]>)>,
}

impl EquirectEnvironmentMap {
    /// Construct from unmultiplied sRGB RGBA pixels and build bounded prefiltered roughness mips.
    pub fn from_rgba_unmultiplied(
        width: u32,
        height: u32,
        rgba: &[[u8; 4]],
    ) -> Result<Self, String> {
        if width == 0 || height == 0 || width > MAX_IBL_WIDTH || height > MAX_IBL_HEIGHT {
            return Err(format!(
                "IBL dimensions {width}x{height} out of bounded range 1..={MAX_IBL_WIDTH} x 1..={MAX_IBL_HEIGHT}"
            ));
        }
        if rgba.len() != (width * height) as usize {
            return Err("IBL pixel buffer length does not match dimensions".into());
        }
        let level0: Vec<[f32; 3]> = rgba
            .iter()
            .map(|c| {
                [
                    srgb_to_linear(f32::from(c[0]) / 255.0),
                    srgb_to_linear(f32::from(c[1]) / 255.0),
                    srgb_to_linear(f32::from(c[2]) / 255.0),
                ]
            })
            .collect();
        Ok(Self::build_mip_chain(width, height, level0))
    }

    /// Generate a deterministic equirectangular IBL texture directly from a studio preset.
    pub fn from_studio_preset(preset: StudioEnvironmentPreset, width: u32, height: u32) -> Self {
        let w = width.clamp(16, MAX_IBL_WIDTH);
        let h = height.clamp(8, MAX_IBL_HEIGHT);
        let spec = EnvironmentLightingSpec {
            preset,
            ..Default::default()
        };
        let mut level0 = Vec::with_capacity((w * h) as usize);
        for y in 0..h {
            let v = (y as f32 + 0.5) / h as f32;
            let theta = v * std::f32::consts::PI;
            let sin_t = theta.sin();
            let cos_t = theta.cos();
            for x in 0..w {
                let u = (x as f32 + 0.5) / w as f32;
                let phi = u * std::f32::consts::TAU;
                let dir = [sin_t * phi.cos(), sin_t * phi.sin(), cos_t];
                level0.push(sample_studio_environment(dir, 0.05, &spec));
            }
        }
        Self::build_mip_chain(w, h, level0)
    }

    fn build_mip_chain(width: u32, height: u32, level0: Vec<[f32; 3]>) -> Self {
        let mut mips = vec![(width, height, level0)];
        for _ in 0..4 {
            let (pw, ph, ref prev) = *mips.last().unwrap();
            if pw <= 4 || ph <= 2 {
                break;
            }
            let nw = (pw / 2).max(2);
            let nh = (ph / 2).max(2);
            let mut next = Vec::with_capacity((nw * nh) as usize);
            for y in 0..nh {
                for x in 0..nw {
                    let sx = (x * 2).min(pw - 1);
                    let sy = (y * 2).min(ph - 1);
                    let sx1 = (sx + 1).min(pw - 1);
                    let sy1 = (sy + 1).min(ph - 1);
                    let a = prev[(sy * pw + sx) as usize];
                    let b = prev[(sy * pw + sx1) as usize];
                    let c = prev[(sy1 * pw + sx) as usize];
                    let d = prev[(sy1 * pw + sx1) as usize];
                    next.push([
                        (a[0] + b[0] + c[0] + d[0]) * 0.25,
                        (a[1] + b[1] + c[1] + d[1]) * 0.25,
                        (a[2] + b[2] + c[2] + d[2]) * 0.25,
                    ]);
                }
            }
            mips.push((nw, nh, next));
        }
        Self {
            width,
            height,
            mip_levels: mips,
        }
    }

    pub fn sample(
        &self,
        reflect_dir: [f32; 3],
        roughness: f32,
        rotation_deg: f32,
        intensity: f32,
    ) -> [f32; 3] {
        if self.mip_levels.is_empty() {
            return [0.0; 3];
        }
        let max_mip = (self.mip_levels.len() - 1) as f32;
        let lod = roughness.clamp(0.0, 1.0) * max_mip;
        let m0 = (lod.floor() as usize).min(self.mip_levels.len() - 1);
        let m1 = (m0 + 1).min(self.mip_levels.len() - 1);
        let frac = lod - m0 as f32;

        let ang = rotation_deg.to_radians();
        let (s, c) = ang.sin_cos();
        let rx = reflect_dir[0] * c - reflect_dir[1] * s;
        let ry = reflect_dir[0] * s + reflect_dir[1] * c;
        let rz = reflect_dir[2].clamp(-1.0, 1.0);

        let u = (ry.atan2(rx) / std::f32::consts::TAU).rem_euclid(1.0);
        let v = (rz.acos() / std::f32::consts::PI).clamp(0.0, 1.0);

        let c0 = sample_mip(&self.mip_levels[m0], u, v);
        let c1 = sample_mip(&self.mip_levels[m1], u, v);
        let mult = intensity.clamp(0.0, 8.0);
        [
            (c0[0] + (c1[0] - c0[0]) * frac) * mult,
            (c0[1] + (c1[1] - c0[1]) * frac) * mult,
            (c0[2] + (c1[2] - c0[2]) * frac) * mult,
        ]
    }
}

fn sample_mip(mip: &(u32, u32, Vec<[f32; 3]>), u: f32, v: f32) -> [f32; 3] {
    let (w, h, ref buf) = *mip;
    let fx = u * (w as f32 - 1.0);
    let fy = v * (h as f32 - 1.0);
    let x0 = (fx.floor() as u32).min(w - 1);
    let y0 = (fy.floor() as u32).min(h - 1);
    let x1 = (x0 + 1) % w;
    let y1 = (y0 + 1).min(h - 1);
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;
    let p00 = buf[(y0 * w + x0) as usize];
    let p10 = buf[(y0 * w + x1) as usize];
    let p01 = buf[(y1 * w + x0) as usize];
    let p11 = buf[(y1 * w + x1) as usize];
    let mut out = [0.0; 3];
    for i in 0..3 {
        let top = p00[i] + (p10[i] - p00[i]) * tx;
        let bot = p01[i] + (p11[i] - p01[i]) * tx;
        out[i] = top + (bot - top) * ty;
    }
    out
}

/// Optional read-only pixel buffer sampler used for CPU backdrop & live-reflection evaluation.
pub type PixelSamplerFn<'a> = &'a dyn Fn([f32; 2], f32) -> Option<[f32; 4]>;

/// Extra context supplied during CPU PBR / optical / reflection shading.
#[derive(Default)]
pub struct PbrSurfaceContext<'a> {
    pub ibl: Option<&'a EquirectEnvironmentMap>,
    pub backdrop_sampler: Option<PixelSamplerFn<'a>>,
    pub live_reflection_sampler: Option<PixelSamplerFn<'a>>,
    pub time_sec: f32,
}

/// Evaluate optical glass refraction, dispersion, Beer–Lambert tint, and Fresnel reflection.
#[allow(clippy::too_many_arguments)]
pub fn evaluate_optical_glass_pixel(
    uv: [f32; 2],
    sdf_dist: f32,
    normal_3d: [f32; 3],
    base_rgb_linear: [f32; 3],
    roughness: f32,
    opt: &OpticalSpec,
    env_spec: &EnvironmentLightingSpec,
    ibl: Option<&EquirectEnvironmentMap>,
    backdrop_sampler: Option<PixelSamplerFn<'_>>,
) -> [f32; 4] {
    let mut n = normal_3d;
    if opt.liquid_glass_curvature > 1e-4 {
        let cx = (uv[0] - 0.5) * 2.0 * opt.liquid_glass_curvature;
        let cy = (uv[1] - 0.5) * 2.0 * opt.liquid_glass_curvature;
        let lx = n[0] + cx * 0.45;
        let ly = n[1] + cy * 0.45;
        let lz = n[2].max(0.25);
        let inv = 1.0 / (lx * lx + ly * ly + lz * lz).sqrt().max(1e-5);
        n = [lx * inv, ly * inv, lz * inv];
    }

    let n_dot_v = n[2].clamp(0.02, 1.0);
    let f0_scalar = dielectric_f0_from_ior(opt.ior);
    let fresnel =
        fresnel_schlick_roughness(n_dot_v, [f0_scalar; 3], roughness)[0].clamp(0.02, 0.98);
    let blur = opt.backdrop_blur_px + roughness * 18.0;
    let shift_scale = (opt.ior - 1.0) * opt.refraction_strength * 0.004;

    let refracted_rgb = if let Some(sampler) = backdrop_sampler {
        let disp = opt.dispersion_strength * 0.45;
        let uv_r = [
            (uv[0] - n[0] * shift_scale * (1.0 - disp)).clamp(0.0, 1.0),
            (uv[1] - n[1] * shift_scale * (1.0 - disp)).clamp(0.0, 1.0),
        ];
        let uv_g = [
            (uv[0] - n[0] * shift_scale).clamp(0.0, 1.0),
            (uv[1] - n[1] * shift_scale).clamp(0.0, 1.0),
        ];
        let uv_b = [
            (uv[0] - n[0] * shift_scale * (1.0 + disp)).clamp(0.0, 1.0),
            (uv[1] - n[1] * shift_scale * (1.0 + disp)).clamp(0.0, 1.0),
        ];
        let sr = sampler(uv_r, blur).unwrap_or([
            base_rgb_linear[0],
            base_rgb_linear[1],
            base_rgb_linear[2],
            1.0,
        ]);
        let sg = sampler(uv_g, blur).unwrap_or([
            base_rgb_linear[0],
            base_rgb_linear[1],
            base_rgb_linear[2],
            1.0,
        ]);
        let sb = sampler(uv_b, blur).unwrap_or([
            base_rgb_linear[0],
            base_rgb_linear[1],
            base_rgb_linear[2],
            1.0,
        ]);
        [
            srgb_to_linear(sr[0]),
            srgb_to_linear(sg[1]),
            srgb_to_linear(sb[2]),
        ]
    } else {
        // Deterministic fallback when host supplies no backdrop texture
        let env_col =
            sample_studio_environment([-n[0], -n[1], n[2]], (roughness + 0.25).min(1.0), env_spec);
        [
            base_rgb_linear[0] * 0.55 + env_col[0] * 0.45,
            base_rgb_linear[1] * 0.55 + env_col[1] * 0.45,
            base_rgb_linear[2] * 0.55 + env_col[2] * 0.45,
        ]
    };

    // Beer-Lambert tinted absorption
    let abs_rgb = parse_hex_rgb_f32(&opt.absorption_color);
    let atten = [
        (-opt.absorption_density * (1.0 - srgb_to_linear(abs_rgb[0])).max(0.02)).exp(),
        (-opt.absorption_density * (1.0 - srgb_to_linear(abs_rgb[1])).max(0.02)).exp(),
        (-opt.absorption_density * (1.0 - srgb_to_linear(abs_rgb[2])).max(0.02)).exp(),
    ];

    let refl_dir = [
        -2.0 * n_dot_v * n[0],
        -2.0 * n_dot_v * n[1],
        1.0 - 2.0 * n_dot_v * n[2],
    ];
    let refl_col = if let Some(map) = ibl {
        map.sample(
            refl_dir,
            roughness,
            env_spec.rotation_deg,
            env_spec.intensity,
        )
    } else {
        sample_studio_environment(refl_dir, roughness, env_spec)
    };

    let edge_rim =
        (1.0 - (-sdf_dist / 8.0).clamp(0.0, 1.0)).clamp(0.0, 1.0) * opt.edge_highlight_strength;
    let trans_w = opt.transmission.clamp(0.0, 1.0) * (1.0 - fresnel);
    let mut out = [0.0; 3];
    for i in 0..3 {
        let transmitted = refracted_rgb[i] * atten[i] * trans_w;
        let reflected = refl_col[i] * fresnel;
        let body = base_rgb_linear[i] * (1.0 - opt.transmission) * (1.0 - fresnel);
        out[i] = transmitted + reflected + body + edge_rim * 0.42;
    }
    let alpha =
        ((1.0 - opt.transmission * 0.48) + fresnel * 0.35 + edge_rim * 0.25).clamp(0.18, 1.0);
    [out[0], out[1], out[2], alpha]
}

fn compute_light_vec_and_atten(
    light: &LightSourceSpec,
    point_px: [f32; 2],
    bounds_px: [f32; 4],
) -> ([f32; 3], f32) {
    let w = (bounds_px[2] - bounds_px[0]).max(1.0);
    let h = (bounds_px[3] - bounds_px[1]).max(1.0);
    match light.kind {
        LightKind::Directional => (light.direction_vec3(), 1.0),
        LightKind::Ambient => ([0.0, 0.0, 1.0], 0.0),
        LightKind::Point => {
            let anchor = light.position_norm.unwrap_or([0.25, 0.2]);
            let lx = bounds_px[0] + anchor[0] * w;
            let ly = bounds_px[1] + anchor[1] * h;
            let dx = lx - point_px[0];
            let dy = ly - point_px[1];
            let dz = light.distance_px.max(24.0);
            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
            let rad = light.attenuation_radius_px.max(32.0);
            let norm_d = (dist / rad).clamp(0.0, 1.5);
            let atten = (1.0 - norm_d * norm_d)
                .max(0.0)
                .powf(light.falloff_exponent.clamp(0.2, 4.0));
            let inv = 1.0 / dist.max(1e-5);
            ([dx * inv, dy * inv, dz * inv], atten)
        }
        LightKind::Spot => {
            let anchor = light.position_norm.unwrap_or([0.5, 0.15]);
            let lx = bounds_px[0] + anchor[0] * w;
            let ly = bounds_px[1] + anchor[1] * h;
            let dx = lx - point_px[0];
            let dy = ly - point_px[1];
            let dz = light.distance_px.max(24.0);
            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
            let inv = 1.0 / dist.max(1e-5);
            let lvec = [dx * inv, dy * inv, dz * inv];
            let rad = light.attenuation_radius_px.max(32.0);
            let dist_atten = (1.0 - (dist / rad).min(1.0).powi(2)).max(0.0);

            let aim = light.spot_direction.unwrap_or([0.0, 0.45]);
            let aim_v = [aim[0], aim[1], -0.85];
            let aim_len = (aim_v[0] * aim_v[0] + aim_v[1] * aim_v[1] + aim_v[2] * aim_v[2])
                .sqrt()
                .max(1e-5);
            let cos_spot = ((-lvec[0] * aim_v[0] - lvec[1] * aim_v[1] - lvec[2] * aim_v[2])
                / aim_len)
                .clamp(-1.0, 1.0);
            let cos_in = light.spot_inner_deg.clamp(1.0, 88.0).to_radians().cos();
            let cos_out = light
                .spot_outer_deg
                .clamp(light.spot_inner_deg + 1.0, 89.0)
                .to_radians()
                .cos();
            let cone = ((cos_spot - cos_out) / (cos_in - cos_out).max(1e-4)).clamp(0.0, 1.0);
            (lvec, dist_atten * cone * cone)
        }
        LightKind::Area => {
            let anchor = light.position_norm.unwrap_or([0.5, 0.2]);
            let area = light.area_size_px.unwrap_or([96.0, 32.0]);
            let lx = bounds_px[0] + anchor[0] * w;
            let ly = bounds_px[1] + anchor[1] * h;
            let cx = point_px[0].clamp(lx - area[0] * 0.5, lx + area[0] * 0.5);
            let cy = point_px[1].clamp(ly - area[1] * 0.5, ly + area[1] * 0.5);
            let dx = cx - point_px[0];
            let dy = cy - point_px[1];
            let dz = light.distance_px.max(32.0);
            let dist = (dx * dx + dy * dy + dz * dz).sqrt();
            let rad = (light.attenuation_radius_px + area[0].max(area[1]) * 0.5).max(48.0);
            let atten = (1.0 - (dist / rad).min(1.0).powi(2)).max(0.0);
            let inv = 1.0 / dist.max(1e-5);
            ([dx * inv, dy * inv, dz * inv], atten)
        }
    }
}

/// Full Cook–Torrance GGX PBR + Sheen + Clearcoat + Iridescence + IBL + Optical surface pixel evaluator.
#[allow(clippy::too_many_arguments)]
pub fn shade_pbr_surface_pixel_with_context(
    point_px: [f32; 2],
    bounds_px: [f32; 4],
    sdf_dist: f32,
    normal_3d: [f32; 3],
    mat: &ProceduralMaterialSpec,
    env: &LightingEnvironment,
    recessed: bool,
    ctx: &PbrSurfaceContext<'_>,
) -> [f32; 4] {
    let w = (bounds_px[2] - bounds_px[0]).max(1.0);
    let h = (bounds_px[3] - bounds_px[1]).max(1.0);
    let uv = [
        ((point_px[0] - bounds_px[0]) / w).clamp(0.0, 1.0),
        ((point_px[1] - bounds_px[1]) / h).clamp(0.0, 1.0),
    ];

    let c_top_srgb = parse_hex_rgb_f32(&mat.base_color);
    let c_bot_srgb = mat
        .secondary_color
        .as_deref()
        .map(parse_hex_rgb_f32)
        .unwrap_or([
            c_top_srgb[0] * 0.78,
            c_top_srgb[1] * 0.78,
            c_top_srgb[2] * 0.78,
        ]);
    let grad_t = if recessed { 1.0 - uv[1] * 0.65 } else { uv[1] };
    let mut albedo = [
        srgb_to_linear(c_top_srgb[0] * (1.0 - grad_t) + c_bot_srgb[0] * grad_t),
        srgb_to_linear(c_top_srgb[1] * (1.0 - grad_t) + c_bot_srgb[1] * grad_t),
        srgb_to_linear(c_top_srgb[2] * (1.0 - grad_t) + c_bot_srgb[2] * grad_t),
    ];

    let mut roughness = mat.roughness.clamp(0.04, 1.0);
    let mut metallic = mat.metallic.clamp(0.0, 1.0);

    // 1. Procedural texture layers (18 generators) + legacy brushed grain fallback
    if let Some(ref tex) = mat.procedural_texture {
        let sample = evaluate_procedural_texture(point_px, uv, tex);
        for ch in &mut albedo {
            *ch = (*ch + sample.albedo_delta).clamp(0.0, 1.0);
        }
        roughness = (roughness + sample.roughness_delta).clamp(0.04, 1.0);
        metallic = (metallic + sample.metallic_delta).clamp(0.0, 1.0);
    } else if mat.grain_intensity > 1e-4 {
        let ang = mat.anisotropy_angle_deg.to_radians();
        let (sa, ca) = ang.sin_cos();
        let gx = point_px[0] * ca - point_px[1] * sa;
        let gy = point_px[0] * sa + point_px[1] * ca;
        let scale = mat.grain_scale_px.max(0.5);
        let sy = gy / scale;
        let fx = gx / (scale * (1.0 + mat.anisotropy * 14.0));
        let y0 = sy.floor() as i32;
        let x0 = fx.floor() as i32;
        let ty = sy - y0 as f32;
        let tx = fx - x0 as f32;
        let sx = tx * tx * (3.0 - 2.0 * tx);
        let sy_w = ty * ty * (3.0 - 2.0 * ty);
        let h2 = |ix: i32, iy: i32| -> f32 {
            let mut h =
                (iy as u32).wrapping_mul(0x9E37_79B9) ^ (ix as u32).wrapping_mul(0x85EB_CA6B);
            h ^= h >> 16;
            h = h.wrapping_mul(0x7FEB_352D);
            h ^= h >> 15;
            ((h & 1023) as f32) / 1023.0
        };
        let v00 = h2(x0, y0);
        let v10 = h2(x0 + 1, y0);
        let v01 = h2(x0, y0 + 1);
        let v11 = h2(x0 + 1, y0 + 1);
        let top = v00 + (v10 - v00) * sx;
        let bot = v01 + (v11 - v01) * sx;
        let hash = top + (bot - top) * sy_w;
        let delta = (hash - 0.35) * mat.grain_intensity * 0.32;
        for ch in &mut albedo {
            *ch = (*ch + delta).clamp(0.0, 1.0);
        }
    }

    // Fast path for flat UI surfaces that opt out of full PBR
    if mat.shading_mode == MaterialShadingMode::StylizedFlat
        || mat.shading_tier == MaterialShadingTier::Flat
    {
        let em = parse_hex_rgb_f32(&mat.emission_color);
        return [
            (linear_to_srgb(albedo[0]) + em[0] * mat.emission_strength).clamp(0.0, 1.0),
            (linear_to_srgb(albedo[1]) + em[1] * mat.emission_strength).clamp(0.0, 1.0),
            (linear_to_srgb(albedo[2]) + em[2] * mat.emission_strength).clamp(0.0, 1.0),
            mat.opacity.clamp(0.0, 1.0),
        ];
    }

    // 2. Presentation-only height/normal perturbation over SDF bevel normal
    let n = perturb_normal_from_height(
        normal_3d,
        point_px,
        uv,
        sdf_dist,
        mat.height_map.as_ref(),
        mat.procedural_texture.as_ref(),
        mat.normal_strength,
    );

    // 3. Optical Glass / Refraction path
    if mat.shading_mode == MaterialShadingMode::Glass || mat.transmission > 0.05 {
        let opt = mat.optical.clone().unwrap_or_else(|| OpticalSpec {
            transmission: mat.transmission.max(0.55),
            ior: mat.ior,
            absorption_color: mat.absorption_color.clone(),
            absorption_density: mat.absorption_density,
            ..Default::default()
        });
        let glass = evaluate_optical_glass_pixel(
            uv,
            sdf_dist,
            n,
            albedo,
            roughness,
            &opt,
            &env.environment,
            ctx.ibl,
            ctx.backdrop_sampler,
        );
        let toned = aces_filmic_tonemap([glass[0], glass[1], glass[2]], env.environment.exposure);
        return [
            linear_to_srgb(toned[0]),
            linear_to_srgb(toned[1]),
            linear_to_srgb(toned[2]),
            (glass[3] * mat.opacity).clamp(0.0, 1.0),
        ];
    }

    // 4. Cook–Torrance GGX Microfacet Shading
    let view = [0.0_f32, 0.0, 1.0];
    let n_dot_v = n[2].clamp(0.04, 1.0);
    let alpha = (roughness * roughness).max(0.004);
    let aniso_rad = mat.anisotropy_angle_deg.to_radians();
    let (as_sin, as_cos) = aniso_rad.sin_cos();
    let tangent = [as_cos, as_sin, 0.0];
    let bitangent = [-as_sin, as_cos, 0.0];
    let ax = (alpha * (1.0 + mat.anisotropy * 0.9)).clamp(0.006, 1.0);
    let ay = (alpha * (1.0 - mat.anisotropy * 0.8)).clamp(0.006, 1.0);

    let dielec_f0 = dielectric_f0_from_ior(mat.ior).max(0.04 * mat.specular_strength);
    let mut f0 = [
        dielec_f0 * (1.0 - metallic) + albedo[0] * metallic,
        dielec_f0 * (1.0 - metallic) + albedo[1] * metallic,
        dielec_f0 * (1.0 - metallic) + albedo[2] * metallic,
    ];
    if mat.iridescence > 1e-4 {
        let irid = thin_film_iridescence_rgb(n_dot_v, mat.thin_film_thickness_nm, 1.38);
        let iw = mat.iridescence.clamp(0.0, 1.0);
        for i in 0..3 {
            f0[i] = f0[i] * (1.0 - iw * 0.65) + irid[i] * iw * 0.65;
        }
    }

    let sheen_col_srgb = parse_hex_rgb_f32(&mat.sheen_color);
    let sheen_col = [
        srgb_to_linear(sheen_col_srgb[0]),
        srgb_to_linear(sheen_col_srgb[1]),
        srgb_to_linear(sheen_col_srgb[2]),
    ];
    let subsurf_srgb = parse_hex_rgb_f32(&mat.subsurface_color);
    let subsurf_col = [
        srgb_to_linear(subsurf_srgb[0]),
        srgb_to_linear(subsurf_srgb[1]),
        srgb_to_linear(subsurf_srgb[2]),
    ];

    let mut accum = [0.0_f32; 3];
    let lights: &[LightSourceSpec] = if env.lights.is_empty() {
        &[LightSourceSpec::default()]
    } else {
        &env.lights
    };

    for light in lights {
        if light.kind == LightKind::Ambient {
            continue;
        }
        let (lvec, atten) = compute_light_vec_and_atten(light, point_px, bounds_px);
        if atten <= 1e-4 {
            continue;
        }
        let n_dot_l = (n[0] * lvec[0] + n[1] * lvec[1] + n[2] * lvec[2]).max(0.0);
        let hx = lvec[0] + view[0];
        let hy = lvec[1] + view[1];
        let hz = lvec[2] + view[2];
        let h_inv = 1.0 / (hx * hx + hy * hy + hz * hz).sqrt().max(1e-5);
        let half = [hx * h_inv, hy * h_inv, hz * h_inv];
        let n_dot_h = (n[0] * half[0] + n[1] * half[1] + n[2] * half[2]).max(0.0);
        let v_dot_h = (view[0] * half[0] + view[1] * half[1] + view[2] * half[2]).max(0.0);

        let d_term = if mat.anisotropy > 0.05 && mat.shading_tier != MaterialShadingTier::FastPbr {
            let t_dot_h = tangent[0] * half[0] + tangent[1] * half[1] + tangent[2] * half[2];
            let b_dot_h = bitangent[0] * half[0] + bitangent[1] * half[1] + bitangent[2] * half[2];
            ggx_ndf_anisotropic(n_dot_h, t_dot_h, b_dot_h, ax, ay)
        } else {
            ggx_ndf(n_dot_h, alpha)
        };
        let g_term = smith_g_ggx(n_dot_v, n_dot_l.max(0.01), alpha);
        let f_term = fresnel_schlick(v_dot_h, f0);
        let denom = (4.0 * n_dot_v * n_dot_l.max(0.01)).max(0.04);

        let sheen_term = if mat.sheen_intensity > 1e-4 {
            charlie_sheen_brdf(n_dot_h, n_dot_v, n_dot_l.max(0.01), mat.sheen_roughness)
                * mat.sheen_intensity
        } else {
            0.0
        };
        let coat_term = clearcoat_lobe(
            n_dot_v,
            n_dot_l.max(0.01),
            n_dot_h,
            mat.clearcoat,
            mat.clearcoat_roughness,
        );

        let lcol_srgb = light.resolved_rgb();
        let lcol = [
            srgb_to_linear(lcol_srgb[0]),
            srgb_to_linear(lcol_srgb[1]),
            srgb_to_linear(lcol_srgb[2]),
        ];
        let radiance_scale = light.intensity * atten;

        for ch in 0..3 {
            let kd = (1.0 - f_term[ch]) * (1.0 - metallic);
            let diff = kd * (albedo[ch] / std::f32::consts::PI) * n_dot_l * light.diffuse_weight;
            let spec = (d_term * g_term * f_term[ch] / denom)
                * mat.specular_strength
                * light.specular_weight
                * n_dot_l;
            let sheen = sheen_col[ch] * sheen_term * n_dot_l;
            let wrap_sss = if mat.subsurface_strength > 1e-4 {
                let wrap = ((n[0] * lvec[0] + n[1] * lvec[1] + n[2] * lvec[2] + 0.45) / 1.45)
                    .clamp(0.0, 1.0);
                subsurf_col[ch] * wrap * mat.subsurface_strength * 0.35
            } else {
                0.0
            };
            accum[ch] += lcol[ch]
                * radiance_scale
                * (diff * 2.2 + spec * 0.85 + sheen + coat_term + wrap_sss);
        }
    }

    // 5. Ambient + IBL / Procedural Studio Reflection + Controlled Live Reflection
    let amb_srgb = parse_hex_rgb_f32(&env.ambient_color);
    let ao = mat.ambient_occlusion.clamp(0.0, 1.0);
    let amb_i = env.ambient_intensity.clamp(0.0, 2.0) * ao;
    let refl_dir = [
        -2.0 * n_dot_v * n[0],
        -2.0 * n_dot_v * n[1],
        1.0 - 2.0 * n_dot_v * n[2],
    ];

    let mut env_spec = if let Some(ibl) = ctx.ibl {
        ibl.sample(
            refl_dir,
            roughness,
            env.environment.rotation_deg,
            env.environment.intensity,
        )
    } else {
        sample_studio_environment(refl_dir, roughness, &env.environment)
    };

    if let (Some(live_spec), Some(sampler)) = (&mat.reflection_source, ctx.live_reflection_sampler)
    {
        let live_uv = [
            (uv[0] + n[0] * live_spec.distortion_strength * 0.12).clamp(0.0, 1.0),
            (uv[1] + n[1] * live_spec.distortion_strength * 0.12).clamp(0.0, 1.0),
        ];
        if let Some(live_srgb) = sampler(live_uv, roughness * live_spec.roughness_blur_scale) {
            let live_lin = [
                srgb_to_linear(live_srgb[0]),
                srgb_to_linear(live_srgb[1]),
                srgb_to_linear(live_srgb[2]),
            ];
            let mix_w = (live_spec.attenuation * live_srgb[3]).clamp(0.0, 1.0);
            for ch in 0..3 {
                env_spec[ch] = env_spec[ch] * (1.0 - mix_w) + live_lin[ch] * mix_w;
            }
        }
    }

    let f_env = fresnel_schlick_roughness(n_dot_v, f0, roughness);
    let sheen_grazing = (1.0 - n_dot_v).powi(3) * mat.sheen_intensity * 0.45;
    for ch in 0..3 {
        let k_d_env = (1.0 - f_env[ch]) * (1.0 - metallic);
        let amb_term = albedo[ch] * k_d_env * (0.28 + srgb_to_linear(amb_srgb[ch]) * amb_i * 0.85);
        let refl_term = env_spec[ch] * f_env[ch] * mat.reflectivity * ao * 0.72;
        let coat_env = if mat.clearcoat > 1e-4 {
            let cf = 0.04 + 0.96 * (1.0 - n_dot_v).powi(5);
            sample_studio_environment(refl_dir, mat.clearcoat_roughness, &env.environment)[ch]
                * cf
                * mat.clearcoat
                * 0.55
        } else {
            0.0
        };
        accum[ch] += amb_term + refl_term + coat_env + sheen_col[ch] * sheen_grazing;
    }

    // 6. SDF bevel edge catch-light / recessed rim
    if mat.bevel_depth_px > 0.05 && sdf_dist < 0.0 && (-sdf_dist) < 2.2 {
        let rim = (1.0 - (-sdf_dist) / 2.2) * 0.16 * (0.45 + metallic * 0.55);
        for ch in &mut accum {
            *ch += if recessed { -rim * 0.4 } else { rim };
        }
    }

    // 7. Emissive + ACES Filmic SDR tone mapping + linear->sRGB
    let em = parse_hex_rgb_f32(&mat.emission_color);
    for ch in 0..3 {
        accum[ch] += srgb_to_linear(em[ch]) * mat.emission_strength;
    }
    let toned = aces_filmic_tonemap(accum, env.environment.exposure);
    [
        linear_to_srgb(toned[0]),
        linear_to_srgb(toned[1]),
        linear_to_srgb(toned[2]),
        mat.opacity.clamp(0.0, 1.0),
    ]
}

/// Pure-context convenience wrapper matching the legacy `shade_procedural_surface_pixel` signature.
pub fn shade_pbr_surface_pixel(
    point_px: [f32; 2],
    bounds_px: [f32; 4],
    sdf_dist: f32,
    normal_3d: [f32; 3],
    mat: &ProceduralMaterialSpec,
    env: &LightingEnvironment,
    recessed: bool,
) -> [f32; 4] {
    shade_pbr_surface_pixel_with_context(
        point_px,
        bounds_px,
        sdf_dist,
        normal_3d,
        mat,
        env,
        recessed,
        &PbrSurfaceContext::default(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn microfacet_brdf_and_studio_env_produce_bounded_physical_values() {
        let d = ggx_ndf(1.0, 0.2);
        let g = smith_g_ggx(0.8, 0.8, 0.2);
        let f = fresnel_schlick(0.2, [0.04; 3]);
        assert!(d > 1.0 && d.is_finite());
        assert!(g > 0.0 && g <= 1.0);
        assert!(f[0] > 0.04 && f[0] <= 1.0);

        let irid_a = thin_film_iridescence_rgb(0.95, 420.0, 1.38);
        let irid_b = thin_film_iridescence_rgb(0.25, 420.0, 1.38);
        assert_ne!(irid_a, irid_b);

        let ibl = EquirectEnvironmentMap::from_studio_preset(
            StudioEnvironmentPreset::ChromeStrips,
            32,
            16,
        );
        let sharp = ibl.sample([0.0, 0.0, 1.0], 0.05, 0.0, 1.0);
        let rough = ibl.sample([0.0, 0.0, 1.0], 0.95, 0.0, 1.0);
        assert!(sharp.iter().all(|v| v.is_finite()));
        assert!(rough.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn reflection_dependency_validator_rejects_self_and_cycles() {
        let valid = BTreeMap::from([
            ("glass_panel".into(), "scene_backdrop".into()),
            ("chrome_knob".into(), "glass_panel".into()),
        ]);
        assert!(validate_reflection_dependencies(&valid).is_ok());

        let self_loop = BTreeMap::from([("panel_a".into(), "panel_a".into())]);
        assert!(validate_reflection_dependencies(&self_loop).is_err());

        let cycle = BTreeMap::from([
            ("panel_a".into(), "panel_b".into()),
            ("panel_b".into(), "panel_a".into()),
        ]);
        assert!(validate_reflection_dependencies(&cycle).is_err());
    }
}
