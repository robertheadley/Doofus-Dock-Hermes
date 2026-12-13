//! Toolkit-independent Procedural Lighting, Beautiful-Shadows Layered Soft Shadows,
//! and Parameterized 2.5D Materials (`LightingEnvironment`, `ProceduralShadowSpec`,
//! `ProceduralMaterialSpec`).
//!
//! Attribution: The virtual light-source parameterization and eased multi-layer
//! umbra/penumbra shadow cascade design in `generate_layered_shadows` are adapted
//! from the architectural concepts of `alexwidua/figma-beautiful-shadows`
//! (MIT License: https://github.com/alexwidua/figma-beautiful-shadows).
//!
//! Pure data and math module with zero GUI, GPU, or image-decoding dependencies.

use crate::pbr_shading::{
    EnvironmentLightingSpec, LiveReflectionSourceSpec, OpticalSpec, PbrSurfaceContext,
    shade_pbr_surface_pixel_with_context,
};
use crate::procedural_texture::{
    HeightFieldKind, HeightMapSpec, ProceduralTextureKind, ProceduralTextureLayer,
    ProceduralTextureSpec,
};
use serde::{Deserialize, Serialize};

/// Light emission topology.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LightKind {
    #[default]
    Directional,
    Point,
    Spot,
    Area,
    Ambient,
}

/// Hierarchical scope at which a lighting environment applies.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LightingScope {
    #[default]
    Application,
    Window,
    Panel,
    ComponentLocal,
}

/// Coordinate frame used when interpreting light anchor positions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LightingCoordinateSpace {
    ScreenSpace,
    WindowSpace,
    #[default]
    PanelSpace,
    SurfaceLocal,
}

/// Shadow cascade sampling tier balancing smoothness against draw cost.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShadowQualityTier {
    Low,
    #[default]
    Medium,
    High,
    Ultra,
}

impl ShadowQualityTier {
    pub fn default_layer_count(self) -> u8 {
        match self {
            Self::Low => 2,
            Self::Medium => 4,
            Self::High => 6,
            Self::Ultra => 8,
        }
    }
}

/// Individual virtual or physical light source.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LightSourceSpec {
    pub id: String,
    #[serde(default)]
    pub kind: LightKind,
    /// Horizontal direction in degrees where 0 = +X, 90 = +Y (down), 315 = top-left studio light.
    #[serde(default = "default_azimuth")]
    pub azimuth_deg: f32,
    /// Altitude above the UI plane in degrees (`5.0..=89.0`).
    #[serde(default = "default_elevation")]
    pub elevation_deg: f32,
    /// Normalized `[0..=1, 0..=1]` plane anchor used when `kind == Point`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position_norm: Option<[f32; 2]>,
    #[serde(default = "default_distance_px")]
    pub distance_px: f32,
    #[serde(default = "default_one")]
    pub intensity: f32,
    #[serde(default = "default_white_hex")]
    pub color: String,
    /// Optional color temperature in Kelvin (`2000.0..=12000.0`). Overrides/tints `color` when set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature_k: Option<f32>,
    #[serde(default = "default_source_radius")]
    pub source_radius_px: f32,
    #[serde(default = "default_one")]
    pub diffuse_weight: f32,
    #[serde(default = "default_specular_weight")]
    pub specular_weight: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spot_direction: Option<[f32; 2]>,
    #[serde(default = "default_spot_inner")]
    pub spot_inner_deg: f32,
    #[serde(default = "default_spot_outer")]
    pub spot_outer_deg: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub area_size_px: Option<[f32; 2]>,
    #[serde(default = "default_atten_radius")]
    pub attenuation_radius_px: f32,
    #[serde(default = "default_falloff_exp")]
    pub falloff_exponent: f32,
    #[serde(default)]
    pub coordinate_space: LightingCoordinateSpace,
}

fn default_azimuth() -> f32 {
    315.0
}
fn default_elevation() -> f32 {
    54.0
}
fn default_distance_px() -> f32 {
    360.0
}
fn default_source_radius() -> f32 {
    18.0
}
fn default_one() -> f32 {
    1.0
}
fn default_specular_weight() -> f32 {
    0.85
}
fn default_spot_inner() -> f32 {
    22.0
}
fn default_spot_outer() -> f32 {
    42.0
}
fn default_atten_radius() -> f32 {
    480.0
}
fn default_falloff_exp() -> f32 {
    1.5
}
fn default_white_hex() -> String {
    "#FFFFFF".into()
}

impl Default for LightSourceSpec {
    fn default() -> Self {
        Self {
            id: "key".into(),
            kind: LightKind::Directional,
            azimuth_deg: default_azimuth(),
            elevation_deg: default_elevation(),
            position_norm: None,
            distance_px: default_distance_px(),
            intensity: 1.0,
            color: default_white_hex(),
            temperature_k: Some(5800.0),
            source_radius_px: default_source_radius(),
            diffuse_weight: 1.0,
            specular_weight: default_specular_weight(),
            spot_direction: None,
            spot_inner_deg: default_spot_inner(),
            spot_outer_deg: default_spot_outer(),
            area_size_px: None,
            attenuation_radius_px: default_atten_radius(),
            falloff_exponent: default_falloff_exp(),
            coordinate_space: LightingCoordinateSpace::PanelSpace,
        }
    }
}

impl LightSourceSpec {
    /// Unit 3D vector pointing *towards* the light source in UI surface coordinates (`+x` right, `+y` down, `+z` out toward viewer).
    pub fn direction_vec3(&self) -> [f32; 3] {
        let az = self.azimuth_deg.to_radians();
        let el = self.elevation_deg.clamp(2.0, 89.0).to_radians();
        let cos_el = el.cos();
        [cos_el * az.cos(), cos_el * az.sin(), el.sin()]
    }

    /// Resolve RGB `[0..=1; 3]` light tint combining `color` and optional Kelvin temperature.
    pub fn resolved_rgb(&self) -> [f32; 3] {
        let base = parse_hex_rgb_f32(&self.color);
        if let Some(k) = self.temperature_k {
            let kt = kelvin_to_rgb(k);
            [base[0] * kt[0], base[1] * kt[1], base[2] * kt[2]]
        } else {
            base
        }
    }
}

/// Inheritable lighting environment at app, window, panel, or local control scope.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LightingEnvironment {
    #[serde(default)]
    pub scope: LightingScope,
    #[serde(default = "default_ambient_hex")]
    pub ambient_color: String,
    #[serde(default = "default_ambient_intensity")]
    pub ambient_intensity: f32,
    #[serde(default)]
    pub lights: Vec<LightSourceSpec>,
    #[serde(default)]
    pub shadow_quality: ShadowQualityTier,
    #[serde(default)]
    pub environment: EnvironmentLightingSpec,
}

fn default_ambient_hex() -> String {
    "#9DB4CC".into()
}
fn default_ambient_intensity() -> f32 {
    0.26
}

impl Default for LightingEnvironment {
    fn default() -> Self {
        Self {
            scope: LightingScope::Application,
            ambient_color: default_ambient_hex(),
            ambient_intensity: default_ambient_intensity(),
            lights: vec![LightSourceSpec::default()],
            shadow_quality: ShadowQualityTier::Medium,
            environment: EnvironmentLightingSpec::default(),
        }
    }
}

/// Sparse child override resolved deterministically against an ancestor `LightingEnvironment`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LightingOverride {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scope: Option<LightingScope>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ambient_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ambient_intensity: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_azimuth_deg: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_elevation_deg: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key_intensity: Option<f32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub additional_lights: Vec<LightSourceSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shadow_quality: Option<ShadowQualityTier>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub environment: Option<EnvironmentLightingSpec>,
}

impl LightingEnvironment {
    /// Merge a scoped override onto this environment (App -> Window -> Panel -> Local).
    pub fn resolve_override(&self, child: &LightingOverride) -> Self {
        let mut out = self.clone();
        if let Some(sc) = child.scope {
            out.scope = sc;
        }
        if let Some(ref c) = child.ambient_color {
            out.ambient_color = c.clone();
        }
        if let Some(a) = child.ambient_intensity {
            out.ambient_intensity = a.clamp(0.0, 2.0);
        }
        if let Some(q) = child.shadow_quality {
            out.shadow_quality = q;
        }
        if let Some(ref env) = child.environment {
            out.environment = env.clone();
        }
        if out.lights.is_empty()
            && (child.key_azimuth_deg.is_some()
                || child.key_elevation_deg.is_some()
                || child.key_intensity.is_some())
        {
            out.lights.push(LightSourceSpec::default());
        }
        if let Some(first) = out.lights.first_mut() {
            if let Some(az) = child.key_azimuth_deg {
                first.azimuth_deg = az;
            }
            if let Some(el) = child.key_elevation_deg {
                first.elevation_deg = el;
            }
            if let Some(i) = child.key_intensity {
                first.intensity = i.clamp(0.0, 4.0);
            }
        }
        for l in &child.additional_lights {
            if out.lights.len() < 8 {
                out.lights.push(l.clone());
            }
        }
        out
    }

    pub fn validate(&self) -> Result<(), String> {
        if !self.ambient_intensity.is_finite() || !(0.0..=2.0).contains(&self.ambient_intensity) {
            return Err("LightingEnvironment ambient_intensity must be in 0..=2".into());
        }
        if self.lights.len() > 8 {
            return Err("LightingEnvironment supports at most 8 light sources".into());
        }
        self.environment.validate()?;
        for l in &self.lights {
            if !l.azimuth_deg.is_finite()
                || !l.elevation_deg.is_finite()
                || !l.intensity.is_finite()
                || !(0.0..=16.0).contains(&l.intensity)
                || !l.source_radius_px.is_finite()
                || !(0.0..=512.0).contains(&l.source_radius_px)
                || !l.distance_px.is_finite()
                || l.distance_px <= 0.0
                || !l.attenuation_radius_px.is_finite()
                || l.attenuation_radius_px <= 0.0
                || !l.falloff_exponent.is_finite()
                || l.falloff_exponent <= 0.0
                || !l.spot_inner_deg.is_finite()
                || !l.spot_outer_deg.is_finite()
                || l.spot_inner_deg > l.spot_outer_deg
            {
                return Err(format!("Light '{}' has invalid numeric properties", l.id));
            }
        }
        Ok(())
    }
}

/// Authorable procedural or Beautiful-Shadows-cascade shadow configuration.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProceduralShadowSpec {
    #[serde(default = "default_shadow_layers")]
    pub layers: u8,
    /// Positive elevation casts outer umbra/penumbra drop shadows; negative creates a recessed cavity.
    #[serde(default = "default_elevation_px")]
    pub elevation_px: f32,
    #[serde(default = "default_softness")]
    pub softness: f32,
    #[serde(default)]
    pub spread_px: f32,
    #[serde(default = "default_opacity_045")]
    pub opacity: f32,
    #[serde(default = "default_black_hex")]
    pub color: String,
    #[serde(default)]
    pub colored_tint_strength: f32,
    #[serde(default = "default_true")]
    pub contact_shadow: bool,
    #[serde(default = "default_true")]
    pub ambient_shadow: bool,
    #[serde(default)]
    pub inner_shadow: bool,
    /// When set, bypasses directional calculation and uses this explicit offset.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub manual_offset_px: Option<[f32; 2]>,
}

fn default_shadow_layers() -> u8 {
    4
}
fn default_elevation_px() -> f32 {
    8.0
}
fn default_softness() -> f32 {
    1.0
}
fn default_opacity_045() -> f32 {
    0.45
}
fn default_black_hex() -> String {
    "#05070B".into()
}
fn default_true() -> bool {
    true
}

impl Default for ProceduralShadowSpec {
    fn default() -> Self {
        Self {
            layers: default_shadow_layers(),
            elevation_px: default_elevation_px(),
            softness: default_softness(),
            spread_px: 0.0,
            opacity: default_opacity_045(),
            color: default_black_hex(),
            colored_tint_strength: 0.0,
            contact_shadow: true,
            ambient_shadow: true,
            inner_shadow: false,
            manual_offset_px: None,
        }
    }
}

/// Classification of one resolved shadow pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShadowLayerKind {
    Contact,
    Umbra,
    Penumbra,
    Ambient,
    InnerRecess,
}

/// One resolved shadow layer ready for CPU or GPU SDF shadow evaluation.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResolvedShadowLayer {
    pub kind: ShadowLayerKind,
    pub offset_px: [f32; 2],
    pub blur_px: f32,
    pub spread_px: f32,
    pub opacity: f32,
    pub color_rgba: [f32; 4],
    pub inset: bool,
}

/// Resolve eased multi-layer umbra/penumbra + contact/ambient/inner shadows from SDF elevation and lighting.
pub fn generate_layered_shadows(
    env: &LightingEnvironment,
    spec: &ProceduralShadowSpec,
    surface_rgb: [f32; 3],
) -> Vec<ResolvedShadowLayer> {
    let layer_count = spec.layers.clamp(1, 8).min(
        env.shadow_quality
            .default_layer_count()
            .max(spec.layers.min(8)),
    );
    let base_rgb = parse_hex_rgb_f32(&spec.color);
    let tint_mix = spec.colored_tint_strength.clamp(0.0, 0.75);
    let shadow_rgb = [
        base_rgb[0] * (1.0 - tint_mix) + surface_rgb[0] * tint_mix * 0.45,
        base_rgb[1] * (1.0 - tint_mix) + surface_rgb[1] * tint_mix * 0.45,
        base_rgb[2] * (1.0 - tint_mix) + surface_rgb[2] * tint_mix * 0.45,
    ];

    let mut out = Vec::with_capacity(usize::from(layer_count) + 2);
    let lights: Vec<LightSourceSpec> = if env.lights.is_empty() {
        vec![LightSourceSpec::default()]
    } else {
        env.lights
            .iter()
            .filter(|l| l.kind != LightKind::Ambient)
            .take(2)
            .cloned()
            .collect()
    };

    let elev = spec.elevation_px.abs();
    let is_recessed = spec.inner_shadow || spec.elevation_px < 0.0;
    let softness = spec.softness.clamp(0.15, 4.0);

    if is_recessed {
        let dir = lights
            .first()
            .map(LightSourceSpec::direction_vec3)
            .unwrap_or([0.4, -0.4, 0.8]);
        let depth = elev.max(2.0);
        for i in 0..layer_count.min(3) {
            let t = (i as f32 + 1.0) / layer_count.min(3) as f32;
            let ease = t * t;
            out.push(ResolvedShadowLayer {
                kind: ShadowLayerKind::InnerRecess,
                offset_px: spec
                    .manual_offset_px
                    .unwrap_or([dir[0] * depth * 0.55 * ease, dir[1] * depth * 0.55 * ease]),
                blur_px: (1.5 + depth * 0.75 * ease) * softness,
                spread_px: spec.spread_px,
                opacity: (spec.opacity * (0.65 - 0.18 * t)).clamp(0.02, 0.9),
                color_rgba: [shadow_rgb[0], shadow_rgb[1], shadow_rgb[2], 1.0],
                inset: true,
            });
        }
        return out;
    }

    // Contact shadow right under the silhouette
    if spec.contact_shadow && elev > 0.5 {
        out.push(ResolvedShadowLayer {
            kind: ShadowLayerKind::Contact,
            offset_px: [0.0, (elev * 0.08).clamp(0.5, 2.0)],
            blur_px: (1.0 + elev * 0.12) * softness,
            spread_px: spec.spread_px * 0.5,
            opacity: (spec.opacity * 0.42).clamp(0.03, 0.75),
            color_rgba: [shadow_rgb[0], shadow_rgb[1], shadow_rgb[2], 1.0],
            inset: false,
        });
    }

    // Ambient soft surround
    if spec.ambient_shadow && elev > 0.5 {
        out.push(ResolvedShadowLayer {
            kind: ShadowLayerKind::Ambient,
            offset_px: [0.0, elev * 0.2],
            blur_px: (elev * 1.4 + 4.0) * softness,
            spread_px: spec.spread_px,
            opacity: (spec.opacity * 0.22 * (1.0 + env.ambient_intensity * 0.4)).clamp(0.02, 0.6),
            color_rgba: [shadow_rgb[0], shadow_rgb[1], shadow_rgb[2], 1.0],
            inset: false,
        });
    }

    // Beautiful Shadows eased geometric progression across primary directional lights
    for (li, light) in lights.iter().enumerate() {
        let dir = light.direction_vec3();
        let cot_el = (dir[0].hypot(dir[1]) / dir[2].max(0.18)).clamp(0.1, 3.0);
        let max_dx = spec
            .manual_offset_px
            .map(|o| o[0])
            .unwrap_or(-dir[0].signum() * dir[0].abs() * elev * cot_el);
        let max_dy = spec
            .manual_offset_px
            .map(|o| o[1])
            .unwrap_or(-dir[1].signum() * dir[1].abs() * elev * cot_el);
        let light_scale = if li == 0 { 1.0 } else { 0.45 } * light.intensity.clamp(0.1, 2.0);
        let area_boost = light
            .area_size_px
            .map(|a| (a[0].max(a[1]) / 64.0).clamp(0.0, 2.0))
            .unwrap_or(0.0);
        let penumbra_boost = 1.0 + (light.source_radius_px / 32.0) + area_boost;

        let n = usize::from(layer_count);
        for i in 0..n {
            let t = (i + 1) as f32 / n as f32;
            // Geometric / cubic easing curve matching umbra->penumbra falloff
            let offset_ease = t.powf(1.85);
            let blur_ease = t.powf(2.15);
            let alpha_falloff = (0.35 + 0.65 * (1.0 - t * 0.65)) / n as f32 * 2.2;
            out.push(ResolvedShadowLayer {
                kind: if i == 0 {
                    ShadowLayerKind::Umbra
                } else {
                    ShadowLayerKind::Penumbra
                },
                offset_px: [max_dx * offset_ease, max_dy * offset_ease],
                blur_px: (1.0 + (elev * 2.1 * penumbra_boost) * blur_ease) * softness,
                spread_px: spec.spread_px * (1.0 - 0.5 * t),
                opacity: (spec.opacity * alpha_falloff * light_scale).clamp(0.01, 0.85),
                color_rgba: [shadow_rgb[0], shadow_rgb[1], shadow_rgb[2], 1.0],
                inset: false,
            });
        }
    }
    out
}

/// Shading pipeline style for procedural 2.5D materials.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MaterialShadingMode {
    #[default]
    PhysicallyInspired,
    StylizedFlat,
    Neumorphic,
    Glass,
    RetroBevel,
}

/// Documented PBR approximation tier allowing flat UI surfaces to avoid full PBR overhead.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MaterialShadingTier {
    Flat,
    FastPbr,
    #[default]
    FullPbr,
}

/// Optional stacked coat specification for layered materials (bounded `<= 2`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LayeredCoatSpec {
    pub id: String,
    #[serde(default = "default_white_hex")]
    pub color: String,
    #[serde(default = "default_one")]
    pub weight: f32,
    #[serde(default = "default_roughness")]
    pub roughness: f32,
    #[serde(default)]
    pub metallic: f32,
}

/// Parameterized reusable surface material specification.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProceduralMaterialSpec {
    pub id: String,
    pub base_color: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary_color: Option<String>,
    #[serde(default = "default_roughness")]
    pub roughness: f32,
    #[serde(default)]
    pub metallic: f32,
    #[serde(default = "default_specular")]
    pub specular_strength: f32,
    #[serde(default = "default_reflectivity")]
    pub reflectivity: f32,
    #[serde(default = "default_one")]
    pub opacity: f32,
    #[serde(default = "default_black_hex")]
    pub emission_color: String,
    #[serde(default)]
    pub emission_strength: f32,
    #[serde(default)]
    pub grain_intensity: f32,
    #[serde(default = "default_grain_scale")]
    pub grain_scale_px: f32,
    #[serde(default)]
    pub anisotropy: f32,
    #[serde(default)]
    pub anisotropy_angle_deg: f32,
    #[serde(default = "default_bevel_width")]
    pub bevel_width_px: f32,
    #[serde(default = "default_bevel_depth")]
    pub bevel_depth_px: f32,
    #[serde(default = "default_apparent_height")]
    pub apparent_height_px: f32,
    #[serde(default = "default_one")]
    pub normal_strength: f32,
    #[serde(default)]
    pub shading_mode: MaterialShadingMode,
    #[serde(default)]
    pub shading_tier: MaterialShadingTier,
    #[serde(default)]
    pub transmission: f32,
    #[serde(default = "default_ior")]
    pub ior: f32,
    #[serde(default = "default_one")]
    pub ambient_occlusion: f32,
    #[serde(default = "default_white_hex")]
    pub sheen_color: String,
    #[serde(default)]
    pub sheen_intensity: f32,
    #[serde(default = "default_half")]
    pub sheen_roughness: f32,
    #[serde(default)]
    pub clearcoat: f32,
    #[serde(default = "default_clearcoat_rough")]
    pub clearcoat_roughness: f32,
    #[serde(default)]
    pub iridescence: f32,
    #[serde(default = "default_thin_film")]
    pub thin_film_thickness_nm: f32,
    #[serde(default = "default_white_hex")]
    pub absorption_color: String,
    #[serde(default)]
    pub absorption_density: f32,
    #[serde(default = "default_white_hex")]
    pub subsurface_color: String,
    #[serde(default)]
    pub subsurface_strength: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub procedural_texture: Option<ProceduralTextureSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height_map: Option<HeightMapSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub optical: Option<OpticalSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reflection_source: Option<LiveReflectionSourceSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layered_coats: Vec<LayeredCoatSpec>,
}

fn default_ior() -> f32 {
    1.5
}
fn default_half() -> f32 {
    0.5
}
fn default_clearcoat_rough() -> f32 {
    0.12
}
fn default_thin_film() -> f32 {
    380.0
}

fn default_roughness() -> f32 {
    0.45
}
fn default_specular() -> f32 {
    0.4
}
fn default_reflectivity() -> f32 {
    0.25
}
fn default_grain_scale() -> f32 {
    3.0
}
fn default_bevel_width() -> f32 {
    3.0
}
fn default_bevel_depth() -> f32 {
    1.5
}
fn default_apparent_height() -> f32 {
    4.0
}

impl Default for ProceduralMaterialSpec {
    fn default() -> Self {
        Self {
            id: "brushed_obsidian".into(),
            base_color: "#1B2029".into(),
            secondary_color: Some("#11141B".into()),
            roughness: 0.42,
            metallic: 0.68,
            specular_strength: 0.55,
            reflectivity: 0.38,
            opacity: 1.0,
            emission_color: "#000000".into(),
            emission_strength: 0.0,
            grain_intensity: 0.08,
            grain_scale_px: 2.5,
            anisotropy: 0.78,
            anisotropy_angle_deg: 0.0,
            bevel_width_px: 3.5,
            bevel_depth_px: 1.8,
            apparent_height_px: 6.0,
            normal_strength: 1.0,
            shading_mode: MaterialShadingMode::PhysicallyInspired,
            shading_tier: MaterialShadingTier::FullPbr,
            transmission: 0.0,
            ior: 1.5,
            ambient_occlusion: 1.0,
            sheen_color: "#FFFFFF".into(),
            sheen_intensity: 0.0,
            sheen_roughness: 0.5,
            clearcoat: 0.0,
            clearcoat_roughness: 0.12,
            iridescence: 0.0,
            thin_film_thickness_nm: 380.0,
            absorption_color: "#FFFFFF".into(),
            absorption_density: 0.0,
            subsurface_color: "#FFFFFF".into(),
            subsurface_strength: 0.0,
            procedural_texture: None,
            height_map: None,
            optical: None,
            reflection_source: None,
            layered_coats: Vec::new(),
        }
    }
}

impl ProceduralMaterialSpec {
    pub fn validate(&self) -> Result<(), String> {
        if self.id.trim().is_empty() {
            return Err("ProceduralMaterialSpec requires non-empty id".into());
        }
        let bounded01 = [
            ("roughness", self.roughness),
            ("metallic", self.metallic),
            ("specular_strength", self.specular_strength),
            ("reflectivity", self.reflectivity),
            ("opacity", self.opacity),
            ("grain_intensity", self.grain_intensity),
            ("anisotropy", self.anisotropy),
            ("transmission", self.transmission),
            ("ambient_occlusion", self.ambient_occlusion),
            ("sheen_roughness", self.sheen_roughness),
            ("clearcoat", self.clearcoat),
            ("clearcoat_roughness", self.clearcoat_roughness),
            ("iridescence", self.iridescence),
            ("subsurface_strength", self.subsurface_strength),
        ];
        for (name, val) in bounded01 {
            if !val.is_finite() || !(0.0..=1.0).contains(&val) {
                return Err(format!(
                    "Material '{}' {name} must be finite in 0..=1",
                    self.id
                ));
            }
        }
        if !self.emission_strength.is_finite()
            || !(0.0..=16.0).contains(&self.emission_strength)
            || !self.grain_scale_px.is_finite()
            || self.grain_scale_px <= 0.0
            || !self.bevel_width_px.is_finite()
            || self.bevel_width_px < 0.0
            || !self.bevel_depth_px.is_finite()
            || self.bevel_depth_px < 0.0
            || !self.ior.is_finite()
            || !(1.0..=3.0).contains(&self.ior)
            || !self.sheen_intensity.is_finite()
            || !(0.0..=2.0).contains(&self.sheen_intensity)
            || !self.thin_film_thickness_nm.is_finite()
            || !(60.0..=1500.0).contains(&self.thin_film_thickness_nm)
            || !self.absorption_density.is_finite()
            || !(0.0..=8.0).contains(&self.absorption_density)
        {
            return Err(format!(
                "Material '{}' has invalid physical bounds",
                self.id
            ));
        }
        if self.layered_coats.len() > 2 {
            return Err(format!(
                "Material '{}' exceeds max 2 layered coats",
                self.id
            ));
        }
        if let Some(ref tex) = self.procedural_texture {
            tex.validate()?;
        }
        if let Some(ref hm) = self.height_map {
            hm.validate()?;
        }
        if let Some(ref opt) = self.optical {
            opt.validate()?;
        }
        if let Some(ref refl) = self.reflection_source {
            refl.validate()?;
        }
        Ok(())
    }
}

/// Authoritative list of all 12 reusable parameterized procedural material presets.
pub fn builtin_procedural_materials() -> Vec<ProceduralMaterialSpec> {
    vec![
        ProceduralMaterialSpec {
            id: "brushed_brass".into(),
            base_color: "#C5983E".into(),
            secondary_color: Some("#7C591C".into()),
            roughness: 0.34,
            metallic: 0.92,
            specular_strength: 0.86,
            reflectivity: 0.72,
            grain_intensity: 0.12,
            grain_scale_px: 2.0,
            anisotropy: 0.85,
            anisotropy_angle_deg: 0.0,
            bevel_width_px: 4.0,
            bevel_depth_px: 2.2,
            apparent_height_px: 6.0,
            ..Default::default()
        },
        ProceduralMaterialSpec {
            id: "polished_brass".into(),
            base_color: "#DFB860".into(),
            secondary_color: Some("#8F6722".into()),
            roughness: 0.14,
            metallic: 0.98,
            specular_strength: 0.98,
            reflectivity: 0.90,
            grain_intensity: 0.01,
            grain_scale_px: 1.5,
            anisotropy: 0.15,
            bevel_width_px: 4.5,
            bevel_depth_px: 2.6,
            apparent_height_px: 8.0,
            ..Default::default()
        },
        ProceduralMaterialSpec {
            id: "brushed_aluminum".into(),
            base_color: "#AEB6C2".into(),
            secondary_color: Some("#6F7887".into()),
            roughness: 0.36,
            metallic: 0.88,
            specular_strength: 0.76,
            reflectivity: 0.66,
            grain_intensity: 0.11,
            grain_scale_px: 1.8,
            anisotropy: 0.88,
            bevel_width_px: 3.5,
            bevel_depth_px: 1.8,
            apparent_height_px: 5.0,
            ..Default::default()
        },
        ProceduralMaterialSpec {
            id: "chrome".into(),
            base_color: "#D8E0EA".into(),
            secondary_color: Some("#5B6472".into()),
            roughness: 0.09,
            metallic: 1.0,
            specular_strength: 1.0,
            reflectivity: 0.96,
            grain_intensity: 0.0,
            anisotropy: 0.05,
            bevel_width_px: 5.0,
            bevel_depth_px: 3.0,
            apparent_height_px: 9.0,
            ..Default::default()
        },
        ProceduralMaterialSpec {
            id: "matte_plastic".into(),
            base_color: "#2C323D".into(),
            secondary_color: Some("#21262F".into()),
            roughness: 0.74,
            metallic: 0.04,
            specular_strength: 0.22,
            reflectivity: 0.10,
            grain_intensity: 0.05,
            grain_scale_px: 1.5,
            anisotropy: 0.0,
            bevel_width_px: 2.5,
            bevel_depth_px: 1.0,
            apparent_height_px: 3.0,
            ..Default::default()
        },
        ProceduralMaterialSpec {
            id: "glossy_plastic".into(),
            base_color: "#333A48".into(),
            secondary_color: Some("#1D222B".into()),
            roughness: 0.18,
            metallic: 0.08,
            specular_strength: 0.84,
            reflectivity: 0.54,
            grain_intensity: 0.0,
            anisotropy: 0.0,
            bevel_width_px: 4.0,
            bevel_depth_px: 2.0,
            apparent_height_px: 6.0,
            ..Default::default()
        },
        ProceduralMaterialSpec {
            id: "rubber".into(),
            base_color: "#1B1E24".into(),
            secondary_color: Some("#14171B".into()),
            roughness: 0.88,
            metallic: 0.0,
            specular_strength: 0.10,
            reflectivity: 0.04,
            grain_intensity: 0.08,
            grain_scale_px: 1.2,
            anisotropy: 0.0,
            bevel_width_px: 2.5,
            bevel_depth_px: 0.8,
            apparent_height_px: 4.0,
            ..Default::default()
        },
        ProceduralMaterialSpec {
            id: "bakelite".into(),
            base_color: "#382218".into(),
            secondary_color: Some("#22120C".into()),
            roughness: 0.26,
            metallic: 0.05,
            specular_strength: 0.72,
            reflectivity: 0.42,
            grain_intensity: 0.03,
            grain_scale_px: 3.0,
            anisotropy: 0.12,
            bevel_width_px: 4.0,
            bevel_depth_px: 2.1,
            apparent_height_px: 6.0,
            ..Default::default()
        },
        ProceduralMaterialSpec {
            id: "painted_metal".into(),
            base_color: "#3E5266".into(),
            secondary_color: Some("#293746".into()),
            roughness: 0.40,
            metallic: 0.38,
            specular_strength: 0.56,
            reflectivity: 0.34,
            grain_intensity: 0.04,
            grain_scale_px: 2.0,
            anisotropy: 0.10,
            bevel_width_px: 3.2,
            bevel_depth_px: 1.5,
            apparent_height_px: 5.0,
            ..Default::default()
        },
        ProceduralMaterialSpec {
            id: "glass".into(),
            base_color: "#8AD2EA".into(),
            secondary_color: Some("#274C63".into()),
            roughness: 0.08,
            metallic: 0.12,
            specular_strength: 0.96,
            reflectivity: 0.88,
            opacity: 0.62,
            grain_intensity: 0.0,
            anisotropy: 0.0,
            bevel_width_px: 5.0,
            bevel_depth_px: 2.5,
            apparent_height_px: 10.0,
            shading_mode: MaterialShadingMode::Glass,
            ..Default::default()
        },
        ProceduralMaterialSpec {
            id: "ceramic".into(),
            base_color: "#EAE4D7".into(),
            secondary_color: Some("#C8BFA9".into()),
            roughness: 0.22,
            metallic: 0.02,
            specular_strength: 0.78,
            reflectivity: 0.48,
            grain_intensity: 0.015,
            grain_scale_px: 2.0,
            anisotropy: 0.0,
            bevel_width_px: 3.5,
            bevel_depth_px: 1.6,
            apparent_height_px: 6.0,
            clearcoat: 0.45,
            clearcoat_roughness: 0.14,
            ..Default::default()
        },
        ProceduralMaterialSpec::default(),
        // Extended Universal PBR Material Library (composed strictly from generic capabilities)
        ProceduralMaterialSpec {
            id: "stainless_steel".into(),
            base_color: "#C4CCD4".into(),
            secondary_color: Some("#87919E".into()),
            roughness: 0.24,
            metallic: 0.96,
            specular_strength: 0.92,
            reflectivity: 0.84,
            anisotropy: 0.55,
            bevel_width_px: 3.5,
            bevel_depth_px: 2.0,
            procedural_texture: Some(ProceduralTextureSpec::single(ProceduralTextureLayer {
                kind: ProceduralTextureKind::BrushedMetal,
                scale_px: 2.2,
                intensity: 0.16,
                ..Default::default()
            })),
            ..Default::default()
        },
        ProceduralMaterialSpec {
            id: "anodized_aluminum".into(),
            base_color: "#2C3545".into(),
            secondary_color: Some("#1A202B".into()),
            roughness: 0.44,
            metallic: 0.82,
            specular_strength: 0.68,
            reflectivity: 0.52,
            anisotropy: 0.35,
            sheen_color: "#8BA6CC".into(),
            sheen_intensity: 0.14,
            sheen_roughness: 0.42,
            procedural_texture: Some(ProceduralTextureSpec::single(ProceduralTextureLayer {
                kind: ProceduralTextureKind::Stipple,
                scale_px: 1.6,
                intensity: 0.10,
                ..Default::default()
            })),
            ..Default::default()
        },
        ProceduralMaterialSpec {
            id: "copper".into(),
            base_color: "#D97C54".into(),
            secondary_color: Some("#96492B".into()),
            roughness: 0.18,
            metallic: 0.98,
            specular_strength: 0.94,
            reflectivity: 0.88,
            anisotropy: 0.25,
            ..Default::default()
        },
        ProceduralMaterialSpec {
            id: "gold".into(),
            base_color: "#F3C85A".into(),
            secondary_color: Some("#AE811E".into()),
            roughness: 0.14,
            metallic: 1.0,
            specular_strength: 0.98,
            reflectivity: 0.94,
            anisotropy: 0.12,
            ..Default::default()
        },
        ProceduralMaterialSpec {
            id: "titanium".into(),
            base_color: "#8F949C".into(),
            secondary_color: Some("#5E636B".into()),
            roughness: 0.32,
            metallic: 0.92,
            specular_strength: 0.82,
            reflectivity: 0.72,
            anisotropy: 0.48,
            ..Default::default()
        },
        ProceduralMaterialSpec {
            id: "oxidized_copper".into(),
            base_color: "#578C7A".into(),
            secondary_color: Some("#6D4A36".into()),
            roughness: 0.68,
            metallic: 0.42,
            specular_strength: 0.38,
            reflectivity: 0.28,
            procedural_texture: Some(ProceduralTextureSpec::single(ProceduralTextureLayer {
                kind: ProceduralTextureKind::WeatheringPatina,
                scale_px: 12.0,
                intensity: 0.45,
                octaves: 4,
                roughness_weight: 0.45,
                metallic_weight: -0.35,
                ..Default::default()
            })),
            ..Default::default()
        },
        ProceduralMaterialSpec {
            id: "porcelain".into(),
            base_color: "#F4F2ED".into(),
            secondary_color: Some("#DED9CE".into()),
            roughness: 0.12,
            metallic: 0.0,
            specular_strength: 0.88,
            reflectivity: 0.62,
            clearcoat: 0.82,
            clearcoat_roughness: 0.07,
            subsurface_color: "#FFF1E0".into(),
            subsurface_strength: 0.24,
            ..Default::default()
        },
        ProceduralMaterialSpec {
            id: "clear_glass".into(),
            base_color: "#D8F0FF".into(),
            secondary_color: Some("#88C4E0".into()),
            roughness: 0.05,
            metallic: 0.05,
            specular_strength: 1.0,
            reflectivity: 0.94,
            opacity: 0.58,
            transmission: 0.88,
            ior: 1.52,
            shading_mode: MaterialShadingMode::Glass,
            optical: Some(OpticalSpec {
                transmission: 0.88,
                ior: 1.52,
                dispersion_strength: 0.18,
                refraction_strength: 16.0,
                backdrop_blur_px: 1.5,
                absorption_color: "#DFF4FF".into(),
                absorption_density: 0.08,
                edge_highlight_strength: 0.65,
                liquid_glass_curvature: 0.35,
            }),
            ..Default::default()
        },
        ProceduralMaterialSpec {
            id: "frosted_glass".into(),
            base_color: "#DCE8F2".into(),
            secondary_color: Some("#9DB5C9".into()),
            roughness: 0.42,
            metallic: 0.02,
            specular_strength: 0.72,
            reflectivity: 0.55,
            opacity: 0.78,
            transmission: 0.72,
            ior: 1.49,
            shading_mode: MaterialShadingMode::Glass,
            optical: Some(OpticalSpec {
                transmission: 0.72,
                ior: 1.49,
                dispersion_strength: 0.06,
                refraction_strength: 9.0,
                backdrop_blur_px: 14.0,
                absorption_color: "#E8F2FA".into(),
                absorption_density: 0.18,
                edge_highlight_strength: 0.50,
                liquid_glass_curvature: 0.15,
            }),
            ..Default::default()
        },
        ProceduralMaterialSpec {
            id: "tinted_glass".into(),
            base_color: "#1B6B7C".into(),
            secondary_color: Some("#0D3B47".into()),
            roughness: 0.08,
            metallic: 0.08,
            specular_strength: 0.96,
            reflectivity: 0.84,
            opacity: 0.72,
            transmission: 0.78,
            ior: 1.55,
            shading_mode: MaterialShadingMode::Glass,
            optical: Some(OpticalSpec {
                transmission: 0.78,
                ior: 1.55,
                dispersion_strength: 0.14,
                refraction_strength: 14.0,
                backdrop_blur_px: 3.0,
                absorption_color: "#229BB0".into(),
                absorption_density: 0.65,
                edge_highlight_strength: 0.58,
                liquid_glass_curvature: 0.25,
            }),
            ..Default::default()
        },
        ProceduralMaterialSpec {
            id: "satin".into(),
            base_color: "#7E2E4A".into(),
            secondary_color: Some("#471729".into()),
            roughness: 0.48,
            metallic: 0.04,
            specular_strength: 0.54,
            reflectivity: 0.36,
            sheen_color: "#F6C2D4".into(),
            sheen_intensity: 0.92,
            sheen_roughness: 0.28,
            anisotropy: 0.62,
            ..Default::default()
        },
        ProceduralMaterialSpec {
            id: "fabric".into(),
            base_color: "#434E5E".into(),
            secondary_color: Some("#2E3642".into()),
            roughness: 0.84,
            metallic: 0.0,
            specular_strength: 0.18,
            reflectivity: 0.10,
            sheen_color: "#B4C2D6".into(),
            sheen_intensity: 0.68,
            sheen_roughness: 0.65,
            procedural_texture: Some(ProceduralTextureSpec::single(ProceduralTextureLayer {
                kind: ProceduralTextureKind::FabricWeave,
                scale_px: 4.0,
                intensity: 0.42,
                height_weight: 0.6,
                ..Default::default()
            })),
            ..Default::default()
        },
        ProceduralMaterialSpec {
            id: "leather".into(),
            base_color: "#4A2B1D".into(),
            secondary_color: Some("#2B170E".into()),
            roughness: 0.58,
            metallic: 0.0,
            specular_strength: 0.38,
            reflectivity: 0.22,
            sheen_color: "#9B6D52".into(),
            sheen_intensity: 0.28,
            sheen_roughness: 0.55,
            procedural_texture: Some(ProceduralTextureSpec::single(ProceduralTextureLayer {
                kind: ProceduralTextureKind::LeatherGrain,
                scale_px: 7.0,
                intensity: 0.38,
                height_weight: 0.75,
                ..Default::default()
            })),
            ..Default::default()
        },
        ProceduralMaterialSpec {
            id: "wood".into(),
            base_color: "#7A4F2B".into(),
            secondary_color: Some("#4A2D15".into()),
            roughness: 0.62,
            metallic: 0.0,
            specular_strength: 0.32,
            reflectivity: 0.18,
            anisotropy: 0.35,
            procedural_texture: Some(ProceduralTextureSpec::single(ProceduralTextureLayer {
                kind: ProceduralTextureKind::WoodGrain,
                scale_px: 14.0,
                intensity: 0.48,
                octaves: 4,
                height_weight: 0.45,
                ..Default::default()
            })),
            ..Default::default()
        },
        ProceduralMaterialSpec {
            id: "lacquered_wood".into(),
            base_color: "#6B381E".into(),
            secondary_color: Some("#381B0C".into()),
            roughness: 0.22,
            metallic: 0.02,
            specular_strength: 0.78,
            reflectivity: 0.58,
            clearcoat: 0.92,
            clearcoat_roughness: 0.06,
            procedural_texture: Some(ProceduralTextureSpec::single(ProceduralTextureLayer {
                kind: ProceduralTextureKind::WoodGrain,
                scale_px: 14.0,
                intensity: 0.42,
                octaves: 4,
                height_weight: 0.15,
                ..Default::default()
            })),
            ..Default::default()
        },
        ProceduralMaterialSpec {
            id: "carbon_fiber".into(),
            base_color: "#22262E".into(),
            secondary_color: Some("#111317".into()),
            roughness: 0.26,
            metallic: 0.22,
            specular_strength: 0.76,
            reflectivity: 0.54,
            anisotropy: 0.72,
            anisotropy_angle_deg: 45.0,
            clearcoat: 0.65,
            clearcoat_roughness: 0.10,
            procedural_texture: Some(ProceduralTextureSpec::single(ProceduralTextureLayer {
                kind: ProceduralTextureKind::CarbonFiber,
                scale_px: 5.0,
                intensity: 0.55,
                height_weight: 0.5,
                ..Default::default()
            })),
            ..Default::default()
        },
        ProceduralMaterialSpec {
            id: "iridescent_metal".into(),
            base_color: "#62739A".into(),
            secondary_color: Some("#2C354D".into()),
            roughness: 0.16,
            metallic: 0.94,
            specular_strength: 0.96,
            reflectivity: 0.90,
            iridescence: 0.95,
            thin_film_thickness_nm: 430.0,
            clearcoat: 0.4,
            ..Default::default()
        },
        ProceduralMaterialSpec {
            id: "emissive_display".into(),
            base_color: "#0C141A".into(),
            secondary_color: Some("#060A0E".into()),
            roughness: 0.14,
            metallic: 0.08,
            specular_strength: 0.85,
            reflectivity: 0.68,
            emission_color: "#1CE8B5".into(),
            emission_strength: 0.85,
            clearcoat: 0.75,
            clearcoat_roughness: 0.08,
            procedural_texture: Some(ProceduralTextureSpec::single(ProceduralTextureLayer {
                kind: ProceduralTextureKind::ScanlinesPhosphor,
                scale_px: 3.0,
                intensity: 0.35,
                ..Default::default()
            })),
            height_map: Some(HeightMapSpec {
                kind: HeightFieldKind::EngravedBorder,
                strength: 0.4,
                scale_px: 4.0,
                ..Default::default()
            }),
            ..Default::default()
        },
    ]
}

/// Look up a built-in material preset by ID.
pub fn find_builtin_procedural_material(id: &str) -> Option<ProceduralMaterialSpec> {
    builtin_procedural_materials()
        .into_iter()
        .find(|m| m.id == id)
}

/// Deterministic pure-Rust 2.5D PBR pixel shader matching GPU WGSL evaluation for CPU reference rendering & tests.
pub fn shade_procedural_surface_pixel(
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

/// Extended PBR surface pixel shader supporting IBL, optical backdrop, and live reflection samplers.
#[allow(clippy::too_many_arguments)]
pub fn shade_procedural_surface_pixel_with_context(
    point_px: [f32; 2],
    bounds_px: [f32; 4],
    sdf_dist: f32,
    normal_3d: [f32; 3],
    mat: &ProceduralMaterialSpec,
    env: &LightingEnvironment,
    recessed: bool,
    ctx: &PbrSurfaceContext<'_>,
) -> [f32; 4] {
    shade_pbr_surface_pixel_with_context(
        point_px, bounds_px, sdf_dist, normal_3d, mat, env, recessed, ctx,
    )
}

/// Convert color temperature (`1800K..=15000K`, Tanner Helland approximation) to linear RGB `[0..=1; 3]`.
pub fn kelvin_to_rgb(kelvin: f32) -> [f32; 3] {
    let temp = kelvin.clamp(1800.0, 15000.0) / 100.0;
    let r = if temp <= 66.0 {
        255.0
    } else {
        (329.698_73 * (temp - 60.0).powf(-0.133_204_76)).clamp(0.0, 255.0)
    };
    let g = if temp <= 66.0 {
        (99.470_8 * temp.ln() - 161.119_57).clamp(0.0, 255.0)
    } else {
        (288.122_16 * (temp - 60.0).powf(-0.075_514_846)).clamp(0.0, 255.0)
    };
    let b = if temp >= 66.0 {
        255.0
    } else if temp <= 19.0 {
        0.0
    } else {
        (138.517_73 * (temp - 10.0).ln() - 305.044_8).clamp(0.0, 255.0)
    };
    [r / 255.0, g / 255.0, b / 255.0]
}

/// Parse `#RGB` / `#RRGGBB` / `#RRGGBBAA` hex string into normalized RGB floats.
pub fn parse_hex_rgb_f32(hex: &str) -> [f32; 3] {
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() >= 6
        && let (Ok(r), Ok(g), Ok(b)) = (
            u8::from_str_radix(&clean[0..2], 16),
            u8::from_str_radix(&clean[2..4], 16),
            u8::from_str_radix(&clean[4..6], 16),
        )
    {
        return [
            f32::from(r) / 255.0,
            f32::from(g) / 255.0,
            f32::from(b) / 255.0,
        ];
    }
    [0.5, 0.5, 0.5]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_material_presets_validate_and_shade_cleanly() {
        let presets = builtin_procedural_materials();
        assert!(presets.len() >= 26);
        let env = LightingEnvironment::default();
        for mat in &presets {
            mat.validate().expect("preset should validate");
            let px = shade_procedural_surface_pixel(
                [24.0, 12.0],
                [0.0, 0.0, 64.0, 48.0],
                -2.0,
                [0.0, 0.0, 1.0],
                mat,
                &env,
                false,
            );
            assert!(px.iter().all(|c| c.is_finite() && (0.0..=1.0).contains(c)));
        }
    }

    #[test]
    fn beautiful_shadows_produces_distinct_raised_and_recessed_cascades() {
        let env = LightingEnvironment::default();
        let raised = ProceduralShadowSpec {
            layers: 4,
            elevation_px: 12.0,
            ..Default::default()
        };
        let recessed = ProceduralShadowSpec {
            inner_shadow: true,
            elevation_px: -6.0,
            ..Default::default()
        };
        let r_layers = generate_layered_shadows(&env, &raised, [0.5, 0.4, 0.2]);
        let i_layers = generate_layered_shadows(&env, &recessed, [0.5, 0.4, 0.2]);
        assert!(r_layers.len() >= 4);
        assert!(r_layers.iter().all(|l| !l.inset));
        assert!(i_layers.iter().all(|l| l.inset));
        // Penumbra layers increase in blur monotonically
        let penumbras: Vec<f32> = r_layers
            .iter()
            .filter(|l| matches!(l.kind, ShadowLayerKind::Umbra | ShadowLayerKind::Penumbra))
            .map(|l| l.blur_px)
            .collect();
        assert!(penumbras.windows(2).all(|w| w[1] >= w[0]));
    }

    #[test]
    fn lighting_override_chains_deterministically() {
        let app = LightingEnvironment::default();
        let panel = app.resolve_override(&LightingOverride {
            key_azimuth_deg: Some(210.0),
            ambient_intensity: Some(0.45),
            ..Default::default()
        });
        assert!((panel.lights[0].azimuth_deg - 210.0).abs() < 1e-4);
        assert!((panel.ambient_intensity - 0.45).abs() < 1e-4);
        assert!((panel.lights[0].elevation_deg - app.lights[0].elevation_deg).abs() < 1e-4);
    }
}
