//! Toolkit-independent Photoshop-Actions-inspired composable effect pipelines
//! (`EffectActionSpec`, `EffectStep`, `EffectBlendMode`, `EffectParamSpec`).
//!
//! Pure data contracts with zero GUI, GPU, or image-decoding dependencies.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const EFFECT_ACTION_SCHEMA_VERSION: u32 = 1;
pub const MAX_EFFECT_ACTIONS: usize = 256;
pub const MAX_EFFECT_STEPS_PER_ACTION: usize = 32;
pub const MAX_EFFECT_PARAMS_PER_ACTION: usize = 32;
pub const MAX_EFFECT_GRADIENT_STOPS: usize = 16;
pub const MAX_EFFECT_ID_LEN: usize = 128;
pub const MAX_EFFECT_BLUR_RADIUS_PX: f32 = 128.0;

/// Full W3C/Photoshop compositing blend modes plus pure `Additive` luminosity.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EffectBlendMode {
    #[default]
    Normal,
    Multiply,
    Screen,
    Overlay,
    Darken,
    Lighten,
    ColorDodge,
    ColorBurn,
    HardLight,
    SoftLight,
    Difference,
    Exclusion,
    Hue,
    Saturation,
    Color,
    Luminosity,
    Additive,
}

/// Color space used when interpolating gradient stops.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColorInterpolationSpace {
    #[default]
    Srgb,
    OkLab,
    OkLch,
}

/// Typed parameter declaration exposed by an `EffectActionSpec`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum EffectParamKind {
    Float { default: f32, min: f32, max: f32 },
    Color { default: String },
    Bool { default: bool },
}

/// Named parameter slot on an `EffectActionSpec`, optionally bound to a live stream/state hint.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffectParamSpec {
    pub name: String,
    pub kind: EffectParamKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub binding_hint: Option<String>,
}

/// Mask interpretation kind for `EffectStep::MaskLayer`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MaskKind {
    #[default]
    Alpha,
    Luminance,
}

/// One atomic non-destructive step inside an `EffectActionSpec` chain.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum EffectStep {
    FillLinearGradient {
        angle_deg: f32,
        stops: Vec<(f32, String)>,
        #[serde(default)]
        color_space: ColorInterpolationSpace,
        #[serde(default = "default_one")]
        opacity: f32,
        #[serde(default)]
        blend_mode: EffectBlendMode,
    },
    FillRadialGradient {
        center: [f32; 2],
        radius: f32,
        stops: Vec<(f32, String)>,
        #[serde(default)]
        color_space: ColorInterpolationSpace,
        #[serde(default = "default_one")]
        opacity: f32,
        #[serde(default)]
        blend_mode: EffectBlendMode,
    },
    FillConicGradient {
        center: [f32; 2],
        start_angle_deg: f32,
        stops: Vec<(f32, String)>,
        #[serde(default)]
        color_space: ColorInterpolationSpace,
        #[serde(default = "default_one")]
        opacity: f32,
        #[serde(default)]
        blend_mode: EffectBlendMode,
    },
    ProceduralNoise {
        pattern: String,
        primary_color: String,
        secondary_color: String,
        #[serde(default)]
        angle_deg: f32,
        #[serde(default = "default_noise_scale")]
        scale_px: f32,
        #[serde(default = "default_noise_intensity")]
        intensity: f32,
        #[serde(default)]
        blend_mode: EffectBlendMode,
    },
    BevelEmboss {
        #[serde(default = "default_bevel_angle")]
        light_angle_deg: f32,
        depth_px: f32,
        #[serde(default = "default_bevel_softness")]
        softness_px: f32,
        highlight_color: String,
        shadow_color: String,
        #[serde(default = "default_half")]
        highlight_opacity: f32,
        #[serde(default = "default_half")]
        shadow_opacity: f32,
        #[serde(default)]
        inset: bool,
    },
    InnerGlow {
        color: String,
        radius_px: f32,
        #[serde(default)]
        choke: f32,
        #[serde(default = "default_one")]
        opacity: f32,
        #[serde(default)]
        blend_mode: EffectBlendMode,
    },
    OuterGlow {
        color: String,
        radius_px: f32,
        #[serde(default)]
        spread_px: f32,
        #[serde(default = "default_one")]
        intensity: f32,
        #[serde(default = "default_one")]
        opacity: f32,
        #[serde(default)]
        blend_mode: EffectBlendMode,
    },
    DropShadow {
        #[serde(default)]
        offset_px: [f32; 2],
        blur_px: f32,
        #[serde(default)]
        spread_px: f32,
        color: String,
        #[serde(default = "default_one")]
        opacity: f32,
        #[serde(default)]
        inset: bool,
    },
    DualKawaseBloom {
        #[serde(default = "default_bloom_threshold")]
        threshold: f32,
        radius_px: f32,
        #[serde(default = "default_bloom_passes")]
        passes: u8,
        #[serde(default = "default_one")]
        intensity: f32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tint: Option<String>,
        #[serde(default)]
        blend_mode: EffectBlendMode,
    },
    ContourStroke {
        color: String,
        width_px: f32,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        gradient_stops: Vec<(f32, String)>,
        #[serde(default)]
        gradient_angle_deg: f32,
        #[serde(default)]
        inset_px: f32,
        #[serde(default = "default_one")]
        opacity: f32,
        #[serde(default)]
        blend_mode: EffectBlendMode,
    },
    ColorGrade {
        #[serde(default)]
        exposure: f32,
        #[serde(default = "default_one")]
        contrast: f32,
        #[serde(default = "default_one")]
        saturation: f32,
        #[serde(default)]
        vignette: f32,
    },
    BackdropBlur {
        radius_px: f32,
        #[serde(default = "default_one")]
        saturation: f32,
        #[serde(default = "default_one")]
        brightness: f32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tint: Option<String>,
        #[serde(default)]
        tint_opacity: f32,
    },
    OpticalRefraction {
        #[serde(default = "default_ior")]
        ior: f32,
        #[serde(default = "default_refraction_px")]
        distortion_px: f32,
        #[serde(default)]
        dispersion: f32,
        #[serde(default = "default_half")]
        fresnel_strength: f32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        tint: Option<String>,
        #[serde(default)]
        tint_opacity: f32,
        #[serde(default)]
        blur_radius_px: f32,
    },
    MaskLayer {
        #[serde(default)]
        kind: MaskKind,
        #[serde(default)]
        invert: bool,
        #[serde(default)]
        feather_px: f32,
    },
}

/// Ordered, parameterized effect action pipeline ("Photoshop Action" for UI surfaces).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EffectActionSpec {
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub params: Vec<EffectParamSpec>,
    pub steps: Vec<EffectStep>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub required_capabilities: Vec<String>,
}

fn default_one() -> f32 {
    1.0
}

fn default_half() -> f32 {
    0.5
}

fn default_noise_scale() -> f32 {
    2.0
}

fn default_noise_intensity() -> f32 {
    0.15
}

fn default_bevel_angle() -> f32 {
    120.0
}

fn default_bevel_softness() -> f32 {
    1.0
}

fn default_bloom_threshold() -> f32 {
    0.55
}

fn default_bloom_passes() -> u8 {
    3
}

fn default_ior() -> f32 {
    1.5
}

fn default_refraction_px() -> f32 {
    10.0
}

fn validate_effect_id(id: &str, label: &str) -> Result<(), String> {
    if id.is_empty() || id.len() > MAX_EFFECT_ID_LEN {
        return Err(format!(
            "{label} '{id}' must be between 1 and {MAX_EFFECT_ID_LEN} characters."
        ));
    }
    if !id
        .bytes()
        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'_' | b'-'))
    {
        return Err(format!(
            "{label} '{id}' must contain only lowercase ASCII [a-z0-9._-]."
        ));
    }
    Ok(())
}

fn is_valid_hex_color(value: &str) -> bool {
    value.is_ascii()
        && value.starts_with('#')
        && matches!(value.len(), 7 | 9)
        && value[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn validate_hex_color(value: &str, context: &str) -> Result<(), String> {
    if !is_valid_hex_color(value) {
        return Err(format!(
            "{context} has invalid hex color '{value}'; expected #RRGGBB or #RRGGBBAA."
        ));
    }
    Ok(())
}

fn validate_unit_f32(value: f32, context: &str) -> Result<(), String> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(format!(
            "{context} must be finite in 0.0..=1.0, got {value}."
        ));
    }
    Ok(())
}

fn validate_non_neg_f32(value: f32, max: f32, context: &str) -> Result<(), String> {
    if !value.is_finite() || value < 0.0 || value > max {
        return Err(format!(
            "{context} must be finite in 0.0..={max}, got {value}."
        ));
    }
    Ok(())
}

fn validate_gradient_stops(stops: &[(f32, String)], context: &str) -> Result<(), String> {
    if stops.len() < 2 || stops.len() > MAX_EFFECT_GRADIENT_STOPS {
        return Err(format!(
            "{context} requires 2..={MAX_EFFECT_GRADIENT_STOPS} gradient stops, got {}.",
            stops.len()
        ));
    }
    for (idx, (pos, color)) in stops.iter().enumerate() {
        validate_unit_f32(*pos, &format!("{context} stop[{idx}] position"))?;
        validate_hex_color(color, &format!("{context} stop[{idx}]"))?;
    }
    Ok(())
}

impl EffectActionSpec {
    /// Validate schema version, identifiers, parameter ranges, step bounds, and colors.
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != EFFECT_ACTION_SCHEMA_VERSION {
            return Err(format!(
                "Unsupported EffectActionSpec schema_version {}; expected {EFFECT_ACTION_SCHEMA_VERSION}.",
                self.schema_version
            ));
        }
        validate_effect_id(&self.id, "EffectActionSpec id")?;
        if self.name.trim().is_empty() || self.name.len() > MAX_EFFECT_ID_LEN {
            return Err(format!(
                "EffectActionSpec '{}' requires a non-empty name up to {MAX_EFFECT_ID_LEN} bytes.",
                self.id
            ));
        }
        if self.params.len() > MAX_EFFECT_PARAMS_PER_ACTION {
            return Err(format!(
                "EffectActionSpec '{}' exceeds MAX_EFFECT_PARAMS_PER_ACTION ({MAX_EFFECT_PARAMS_PER_ACTION}).",
                self.id
            ));
        }
        let mut seen_params = BTreeSet::new();
        for param in &self.params {
            validate_effect_id(&param.name, "EffectParamSpec name")?;
            if !seen_params.insert(param.name.as_str()) {
                return Err(format!(
                    "EffectActionSpec '{}' has duplicate parameter '{}'.",
                    self.id, param.name
                ));
            }
            match &param.kind {
                EffectParamKind::Float { default, min, max } => {
                    if !default.is_finite() || !min.is_finite() || !max.is_finite() || min > max {
                        return Err(format!(
                            "Parameter '{}' in '{}' has invalid float range.",
                            param.name, self.id
                        ));
                    }
                    if default < min || default > max {
                        return Err(format!(
                            "Parameter '{}' default {default} in '{}' must lie in [{min}, {max}].",
                            param.name, self.id
                        ));
                    }
                }
                EffectParamKind::Color { default } => {
                    validate_hex_color(
                        default,
                        &format!("Parameter '{}' in '{}'", param.name, self.id),
                    )?;
                }
                EffectParamKind::Bool { .. } => {}
            }
        }
        if self.steps.is_empty() || self.steps.len() > MAX_EFFECT_STEPS_PER_ACTION {
            return Err(format!(
                "EffectActionSpec '{}' requires 1..={MAX_EFFECT_STEPS_PER_ACTION} steps, got {}.",
                self.id,
                self.steps.len()
            ));
        }
        for (idx, step) in self.steps.iter().enumerate() {
            validate_step(step, &self.id, idx)?;
        }
        Ok(())
    }

    /// Maximum outer padding (in logical px) required around the base contour
    /// so outer glows, drop shadows, and Kawase bloom halos do not clip.
    pub fn outer_padding_px(&self) -> f32 {
        let mut pad = 0.0_f32;
        for step in &self.steps {
            match step {
                EffectStep::OuterGlow {
                    radius_px,
                    spread_px,
                    ..
                } => {
                    pad = pad.max(radius_px.max(0.0) + spread_px.max(0.0));
                }
                EffectStep::DropShadow {
                    offset_px,
                    blur_px,
                    spread_px,
                    inset,
                    ..
                } if !inset => {
                    let ox = offset_px[0].abs();
                    let oy = offset_px[1].abs();
                    pad = pad.max(blur_px.max(0.0) + spread_px.max(0.0) + ox.max(oy));
                }
                EffectStep::DualKawaseBloom { radius_px, .. } => {
                    pad = pad.max(radius_px.max(0.0));
                }
                _ => {}
            }
        }
        pad.clamp(0.0, MAX_EFFECT_BLUR_RADIUS_PX)
    }
}

fn validate_step(step: &EffectStep, action_id: &str, idx: usize) -> Result<(), String> {
    let ctx = format!("EffectActionSpec '{action_id}' step[{idx}]");
    match step {
        EffectStep::FillLinearGradient {
            angle_deg,
            stops,
            opacity,
            ..
        } => {
            if !angle_deg.is_finite() {
                return Err(format!("{ctx} angle_deg must be finite."));
            }
            validate_gradient_stops(stops, &ctx)?;
            validate_unit_f32(*opacity, &format!("{ctx} opacity"))?;
        }
        EffectStep::FillRadialGradient {
            center,
            radius,
            stops,
            opacity,
            ..
        } => {
            if !center.iter().all(|v| v.is_finite()) || !radius.is_finite() || *radius <= 0.0 {
                return Err(format!(
                    "{ctx} requires finite center and positive finite radius."
                ));
            }
            validate_gradient_stops(stops, &ctx)?;
            validate_unit_f32(*opacity, &format!("{ctx} opacity"))?;
        }
        EffectStep::FillConicGradient {
            center,
            start_angle_deg,
            stops,
            opacity,
            ..
        } => {
            if !center.iter().all(|v| v.is_finite()) || !start_angle_deg.is_finite() {
                return Err(format!("{ctx} requires finite center and start_angle_deg."));
            }
            validate_gradient_stops(stops, &ctx)?;
            validate_unit_f32(*opacity, &format!("{ctx} opacity"))?;
        }
        EffectStep::ProceduralNoise {
            pattern,
            primary_color,
            secondary_color,
            angle_deg,
            scale_px,
            intensity,
            ..
        } => {
            if !matches!(
                pattern.as_str(),
                "brushed_metal" | "fine_grain" | "scanlines" | "knurled_ridges"
            ) {
                return Err(format!("{ctx} unsupported noise pattern '{pattern}'."));
            }
            validate_hex_color(primary_color, &format!("{ctx} primary_color"))?;
            validate_hex_color(secondary_color, &format!("{ctx} secondary_color"))?;
            if !angle_deg.is_finite() {
                return Err(format!("{ctx} angle_deg must be finite."));
            }
            if !scale_px.is_finite() || *scale_px <= 0.0 || *scale_px > 256.0 {
                return Err(format!("{ctx} scale_px must be finite in (0, 256]."));
            }
            validate_unit_f32(*intensity, &format!("{ctx} intensity"))?;
        }
        EffectStep::BevelEmboss {
            light_angle_deg,
            depth_px,
            softness_px,
            highlight_color,
            shadow_color,
            highlight_opacity,
            shadow_opacity,
            ..
        } => {
            if !light_angle_deg.is_finite() {
                return Err(format!("{ctx} light_angle_deg must be finite."));
            }
            validate_non_neg_f32(*depth_px, 64.0, &format!("{ctx} depth_px"))?;
            validate_non_neg_f32(*softness_px, 32.0, &format!("{ctx} softness_px"))?;
            validate_hex_color(highlight_color, &format!("{ctx} highlight_color"))?;
            validate_hex_color(shadow_color, &format!("{ctx} shadow_color"))?;
            validate_unit_f32(*highlight_opacity, &format!("{ctx} highlight_opacity"))?;
            validate_unit_f32(*shadow_opacity, &format!("{ctx} shadow_opacity"))?;
        }
        EffectStep::InnerGlow {
            color,
            radius_px,
            choke,
            opacity,
            ..
        } => {
            validate_hex_color(color, &format!("{ctx} color"))?;
            validate_non_neg_f32(
                *radius_px,
                MAX_EFFECT_BLUR_RADIUS_PX,
                &format!("{ctx} radius_px"),
            )?;
            validate_unit_f32(*choke, &format!("{ctx} choke"))?;
            validate_unit_f32(*opacity, &format!("{ctx} opacity"))?;
        }
        EffectStep::OuterGlow {
            color,
            radius_px,
            spread_px,
            intensity,
            opacity,
            ..
        } => {
            validate_hex_color(color, &format!("{ctx} color"))?;
            validate_non_neg_f32(
                *radius_px,
                MAX_EFFECT_BLUR_RADIUS_PX,
                &format!("{ctx} radius_px"),
            )?;
            validate_non_neg_f32(*spread_px, 64.0, &format!("{ctx} spread_px"))?;
            validate_non_neg_f32(*intensity, 8.0, &format!("{ctx} intensity"))?;
            validate_unit_f32(*opacity, &format!("{ctx} opacity"))?;
        }
        EffectStep::DropShadow {
            offset_px,
            blur_px,
            spread_px,
            color,
            opacity,
            ..
        } => {
            if !offset_px.iter().all(|v| v.is_finite() && v.abs() <= 256.0) {
                return Err(format!("{ctx} offset_px must be finite in [-256, 256]."));
            }
            validate_non_neg_f32(
                *blur_px,
                MAX_EFFECT_BLUR_RADIUS_PX,
                &format!("{ctx} blur_px"),
            )?;
            validate_non_neg_f32(*spread_px, 64.0, &format!("{ctx} spread_px"))?;
            validate_hex_color(color, &format!("{ctx} color"))?;
            validate_unit_f32(*opacity, &format!("{ctx} opacity"))?;
        }
        EffectStep::DualKawaseBloom {
            threshold,
            radius_px,
            passes,
            intensity,
            tint,
            ..
        } => {
            validate_unit_f32(*threshold, &format!("{ctx} threshold"))?;
            validate_non_neg_f32(
                *radius_px,
                MAX_EFFECT_BLUR_RADIUS_PX,
                &format!("{ctx} radius_px"),
            )?;
            if !(1..=6).contains(passes) {
                return Err(format!("{ctx} passes must be in 1..=6, got {passes}."));
            }
            validate_non_neg_f32(*intensity, 8.0, &format!("{ctx} intensity"))?;
            if let Some(t) = tint {
                validate_hex_color(t, &format!("{ctx} tint"))?;
            }
        }
        EffectStep::ContourStroke {
            color,
            width_px,
            gradient_stops,
            gradient_angle_deg,
            inset_px,
            opacity,
            ..
        } => {
            validate_hex_color(color, &format!("{ctx} color"))?;
            validate_non_neg_f32(*width_px, 32.0, &format!("{ctx} width_px"))?;
            if !gradient_stops.is_empty() {
                validate_gradient_stops(gradient_stops, &ctx)?;
            }
            if !gradient_angle_deg.is_finite() || !inset_px.is_finite() || inset_px.abs() > 64.0 {
                return Err(format!("{ctx} invalid gradient_angle_deg or inset_px."));
            }
            validate_unit_f32(*opacity, &format!("{ctx} opacity"))?;
        }
        EffectStep::ColorGrade {
            exposure,
            contrast,
            saturation,
            vignette,
        } => {
            if !exposure.is_finite() || !(-4.0..=4.0).contains(exposure) {
                return Err(format!("{ctx} exposure must be finite in -4.0..=4.0."));
            }
            validate_non_neg_f32(*contrast, 4.0, &format!("{ctx} contrast"))?;
            validate_non_neg_f32(*saturation, 4.0, &format!("{ctx} saturation"))?;
            validate_unit_f32(*vignette, &format!("{ctx} vignette"))?;
        }
        EffectStep::BackdropBlur {
            radius_px,
            saturation,
            brightness,
            tint,
            tint_opacity,
        } => {
            validate_non_neg_f32(
                *radius_px,
                MAX_EFFECT_BLUR_RADIUS_PX,
                &format!("{ctx} radius_px"),
            )?;
            validate_non_neg_f32(*saturation, 4.0, &format!("{ctx} saturation"))?;
            validate_non_neg_f32(*brightness, 4.0, &format!("{ctx} brightness"))?;
            if let Some(t) = tint {
                validate_hex_color(t, &format!("{ctx} tint"))?;
            }
            validate_unit_f32(*tint_opacity, &format!("{ctx} tint_opacity"))?;
        }
        EffectStep::OpticalRefraction {
            ior,
            distortion_px,
            dispersion,
            fresnel_strength,
            tint,
            tint_opacity,
            blur_radius_px,
        } => {
            if !ior.is_finite() || !(1.0..=2.6).contains(ior) {
                return Err(format!("{ctx} ior must be finite in 1.0..=2.6."));
            }
            validate_non_neg_f32(*distortion_px, 64.0, &format!("{ctx} distortion_px"))?;
            validate_unit_f32(*dispersion, &format!("{ctx} dispersion"))?;
            validate_non_neg_f32(*fresnel_strength, 2.0, &format!("{ctx} fresnel_strength"))?;
            if let Some(t) = tint {
                validate_hex_color(t, &format!("{ctx} tint"))?;
            }
            validate_unit_f32(*tint_opacity, &format!("{ctx} tint_opacity"))?;
            validate_non_neg_f32(
                *blur_radius_px,
                MAX_EFFECT_BLUR_RADIUS_PX,
                &format!("{ctx} blur_radius_px"),
            )?;
        }
        EffectStep::MaskLayer { feather_px, .. } => {
            validate_non_neg_f32(*feather_px, 64.0, &format!("{ctx} feather_px"))?;
        }
    }
    Ok(())
}

/// Built-in Photoshop-Action-style presets inspired by CUIVRÉ hardware surfaces and glass UIs.
pub fn builtin_effect_action_presets() -> Vec<EffectActionSpec> {
    vec![
        EffectActionSpec {
            schema_version: EFFECT_ACTION_SCHEMA_VERSION,
            id: "action.cuivre.obsidian_card".into(),
            name: "CUIVRÉ Obsidian Chassis Card".into(),
            description: "Dark brushed anodized surface with subtle specular top bevel and shadow.".into(),
            params: vec![EffectParamSpec {
                name: "light_angle_deg".into(),
                kind: EffectParamKind::Float {
                    default: 115.0,
                    min: 0.0,
                    max: 360.0,
                },
                binding_hint: Some("theme.lighting.angle".into()),
            }],
            steps: vec![
                EffectStep::DropShadow {
                    offset_px: [0.0, 3.0],
                    blur_px: 10.0,
                    spread_px: 0.0,
                    color: "#000000B8".into(),
                    opacity: 0.85,
                    inset: false,
                },
                EffectStep::FillLinearGradient {
                    angle_deg: 180.0,
                    stops: vec![
                        (0.0, "#1E222A".into()),
                        (0.5, "#15181E".into()),
                        (1.0, "#101217".into()),
                    ],
                    color_space: ColorInterpolationSpace::OkLab,
                    opacity: 1.0,
                    blend_mode: EffectBlendMode::Normal,
                },
                EffectStep::ProceduralNoise {
                    pattern: "brushed_metal".into(),
                    primary_color: "#222730".into(),
                    secondary_color: "#111419".into(),
                    angle_deg: 0.0,
                    scale_px: 6.0,
                    intensity: 0.14,
                    blend_mode: EffectBlendMode::Overlay,
                },
                EffectStep::BevelEmboss {
                    light_angle_deg: 115.0,
                    depth_px: 1.5,
                    softness_px: 1.0,
                    highlight_color: "#8FA4C2".into(),
                    shadow_color: "#050608".into(),
                    highlight_opacity: 0.28,
                    shadow_opacity: 0.65,
                    inset: false,
                },
                EffectStep::ContourStroke {
                    color: "#2D333F".into(),
                    width_px: 1.0,
                    gradient_stops: vec![
                        (0.0, "#4B5568".into()),
                        (0.45, "#282D38".into()),
                        (1.0, "#181B22".into()),
                    ],
                    gradient_angle_deg: 180.0,
                    inset_px: 0.5,
                    opacity: 0.9,
                    blend_mode: EffectBlendMode::Normal,
                },
            ],
            required_capabilities: vec![],
        },
        EffectActionSpec {
            schema_version: EFFECT_ACTION_SCHEMA_VERSION,
            id: "action.cuivre.amber_metal_active".into(),
            name: "CUIVRÉ Amber Luminous Metal".into(),
            description: "Warm brushed brass fill with specular rim bevel, inner glow, and Dual-Kawase amber bloom.".into(),
            params: vec![
                EffectParamSpec {
                    name: "glow_intensity".into(),
                    kind: EffectParamKind::Float {
                        default: 1.15,
                        min: 0.0,
                        max: 4.0,
                    },
                    binding_hint: Some("ui.active_intensity".into()),
                },
                EffectParamSpec {
                    name: "light_angle_deg".into(),
                    kind: EffectParamKind::Float {
                        default: 115.0,
                        min: 0.0,
                        max: 360.0,
                    },
                    binding_hint: None,
                },
            ],
            steps: vec![
                EffectStep::OuterGlow {
                    color: "#F59E28".into(),
                    radius_px: 12.0,
                    spread_px: 1.0,
                    intensity: 1.15,
                    opacity: 0.72,
                    blend_mode: EffectBlendMode::Additive,
                },
                EffectStep::FillLinearGradient {
                    angle_deg: 180.0,
                    stops: vec![
                        (0.0, "#FAD078".into()),
                        (0.42, "#D88926".into()),
                        (1.0, "#94500E".into()),
                    ],
                    color_space: ColorInterpolationSpace::OkLab,
                    opacity: 1.0,
                    blend_mode: EffectBlendMode::Normal,
                },
                EffectStep::ProceduralNoise {
                    pattern: "brushed_metal".into(),
                    primary_color: "#F9D68A".into(),
                    secondary_color: "#7C420A".into(),
                    angle_deg: 0.0,
                    scale_px: 5.0,
                    intensity: 0.12,
                    blend_mode: EffectBlendMode::SoftLight,
                },
                EffectStep::BevelEmboss {
                    light_angle_deg: 115.0,
                    depth_px: 1.75,
                    softness_px: 1.0,
                    highlight_color: "#FFF4D4".into(),
                    shadow_color: "#361802".into(),
                    highlight_opacity: 0.65,
                    shadow_opacity: 0.65,
                    inset: false,
                },
                EffectStep::InnerGlow {
                    color: "#FFEAB0".into(),
                    radius_px: 6.0,
                    choke: 0.2,
                    opacity: 0.45,
                    blend_mode: EffectBlendMode::Screen,
                },
                EffectStep::DualKawaseBloom {
                    threshold: 0.62,
                    radius_px: 8.0,
                    passes: 3,
                    intensity: 0.85,
                    tint: Some("#FFB948".into()),
                    blend_mode: EffectBlendMode::Additive,
                },
            ],
            required_capabilities: vec![],
        },
        EffectActionSpec {
            schema_version: EFFECT_ACTION_SCHEMA_VERSION,
            id: "action.cuivre.cyan_luminous_panel".into(),
            name: "CUIVRÉ Cyan Phosphor Scope".into(),
            description: "Deep telemetry well with faint scanlines, specular edge, and cyan Dual-Kawase bloom.".into(),
            params: vec![EffectParamSpec {
                name: "glow_intensity".into(),
                kind: EffectParamKind::Float {
                    default: 1.0,
                    min: 0.0,
                    max: 4.0,
                },
                binding_hint: Some("audio.rms".into()),
            }],
            steps: vec![
                EffectStep::FillLinearGradient {
                    angle_deg: 180.0,
                    stops: vec![(0.0, "#0A141A".into()), (1.0, "#0F222C".into())],
                    color_space: ColorInterpolationSpace::OkLab,
                    opacity: 1.0,
                    blend_mode: EffectBlendMode::Normal,
                },
                EffectStep::ProceduralNoise {
                    pattern: "scanlines".into(),
                    primary_color: "#122B38".into(),
                    secondary_color: "#071016".into(),
                    angle_deg: 0.0,
                    scale_px: 2.0,
                    intensity: 0.18,
                    blend_mode: EffectBlendMode::Multiply,
                },
                EffectStep::InnerGlow {
                    color: "#22E2FF".into(),
                    radius_px: 10.0,
                    choke: 0.15,
                    opacity: 0.35,
                    blend_mode: EffectBlendMode::Screen,
                },
                EffectStep::DualKawaseBloom {
                    threshold: 0.45,
                    radius_px: 10.0,
                    passes: 3,
                    intensity: 0.9,
                    tint: Some("#2CE6FF".into()),
                    blend_mode: EffectBlendMode::Additive,
                },
                EffectStep::ContourStroke {
                    color: "#299EB8".into(),
                    width_px: 1.0,
                    gradient_stops: vec![],
                    gradient_angle_deg: 0.0,
                    inset_px: 0.5,
                    opacity: 0.75,
                    blend_mode: EffectBlendMode::Normal,
                },
            ],
            required_capabilities: vec![],
        },
        EffectActionSpec {
            schema_version: EFFECT_ACTION_SCHEMA_VERSION,
            id: "action.cuivre.recessed_well".into(),
            name: "CUIVRÉ Recessed Instrument Well".into(),
            description: "Inset matte trough for keyboard, slider tracks, and breath-pressure tubes.".into(),
            params: vec![],
            steps: vec![
                EffectStep::FillLinearGradient {
                    angle_deg: 180.0,
                    stops: vec![(0.0, "#0A0C10".into()), (1.0, "#141820".into())],
                    color_space: ColorInterpolationSpace::Srgb,
                    opacity: 1.0,
                    blend_mode: EffectBlendMode::Normal,
                },
                EffectStep::DropShadow {
                    offset_px: [0.0, 2.0],
                    blur_px: 6.0,
                    spread_px: 0.0,
                    color: "#000000E0".into(),
                    opacity: 0.9,
                    inset: true,
                },
                EffectStep::BevelEmboss {
                    light_angle_deg: 115.0,
                    depth_px: 1.5,
                    softness_px: 0.75,
                    highlight_color: "#434C5E".into(),
                    shadow_color: "#020305".into(),
                    highlight_opacity: 0.35,
                    shadow_opacity: 0.8,
                    inset: true,
                },
            ],
            required_capabilities: vec![],
        },
        EffectActionSpec {
            schema_version: EFFECT_ACTION_SCHEMA_VERSION,
            id: "action.glass.frosted_surface".into(),
            name: "Frosted Acrylic Glass Surface".into(),
            description: "Backdrop blur with subtle saturation boost, fine noise grain, and crisp edge highlight.".into(),
            params: vec![EffectParamSpec {
                name: "blur_radius_px".into(),
                kind: EffectParamKind::Float {
                    default: 14.0,
                    min: 0.0,
                    max: 64.0,
                },
                binding_hint: None,
            }],
            steps: vec![
                EffectStep::BackdropBlur {
                    radius_px: 14.0,
                    saturation: 1.15,
                    brightness: 1.04,
                    tint: Some("#18202C".into()),
                    tint_opacity: 0.58,
                },
                EffectStep::ProceduralNoise {
                    pattern: "fine_grain".into(),
                    primary_color: "#FFFFFF".into(),
                    secondary_color: "#000000".into(),
                    angle_deg: 0.0,
                    scale_px: 1.0,
                    intensity: 0.04,
                    blend_mode: EffectBlendMode::SoftLight,
                },
                EffectStep::ContourStroke {
                    color: "#FFFFFF".into(),
                    width_px: 1.0,
                    gradient_stops: vec![
                        (0.0, "#FFFFFF66".into()),
                        (1.0, "#FFFFFF1A".into()),
                    ],
                    gradient_angle_deg: 180.0,
                    inset_px: 0.5,
                    opacity: 0.85,
                    blend_mode: EffectBlendMode::Normal,
                },
            ],
            required_capabilities: vec![],
        },
    ]
}

/// Look up a built-in `EffectActionSpec` preset by canonical ID.
pub fn find_builtin_effect_action(id: &str) -> Option<EffectActionSpec> {
    builtin_effect_action_presets()
        .into_iter()
        .find(|spec| spec.id == id)
}

/// Dirty-step invalidation event emitted when a UDE/SPSC stream sample mutates
/// an [`EffectActionSpec`] uniform parameter (`EFFECT_ACTION_PIPELINE_RFC.md` Phase 4).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DirtyEffectStepUpdate {
    pub action_id: String,
    pub param_name: String,
    pub previous_value: f32,
    pub new_value: f32,
    pub dirty_step_indices: Vec<usize>,
    pub earliest_dirty_step: usize,
}

/// Reactive parameter binding & minimal dirty-step tracker over one [`EffectActionSpec`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EffectActionDirtyStepBridge {
    pub action_id: String,
    params: BTreeMap<String, f32>,
    bounds: BTreeMap<String, (f32, f32)>,
    binding_to_param: BTreeMap<String, String>,
    param_to_steps: BTreeMap<String, Vec<usize>>,
}

impl EffectActionDirtyStepBridge {
    /// Derive initial parameter defaults, clamping bounds, stream bindings, and
    /// step-level dependency indices directly from `action`.
    pub fn from_action(action: &EffectActionSpec) -> Self {
        let mut params = BTreeMap::new();
        let mut bounds = BTreeMap::new();
        let mut binding_to_param = BTreeMap::new();
        let mut param_to_steps = BTreeMap::new();
        let all_steps: Vec<usize> = (0..action.steps.len()).collect();

        for param in &action.params {
            if let EffectParamKind::Float { default, min, max } = param.kind {
                params.insert(param.name.clone(), default.clamp(min, max));
                bounds.insert(param.name.clone(), (min, max));
                binding_to_param.insert(param.name.clone(), param.name.clone());
                if let Some(ref hint) = param.binding_hint {
                    binding_to_param.insert(hint.clone(), param.name.clone());
                }
                let matched_steps = Self::infer_dependent_steps(&param.name, &action.steps);
                param_to_steps.insert(
                    param.name.clone(),
                    if matched_steps.is_empty() {
                        all_steps.clone()
                    } else {
                        matched_steps
                    },
                );
            }
        }

        Self {
            action_id: action.id.clone(),
            params,
            bounds,
            binding_to_param,
            param_to_steps,
        }
    }

    fn infer_dependent_steps(param_name: &str, steps: &[EffectStep]) -> Vec<usize> {
        let lower = param_name.to_ascii_lowercase();
        let mut out = Vec::new();
        for (idx, step) in steps.iter().enumerate() {
            let hits = if lower.contains("glow") || lower.contains("bloom") {
                matches!(
                    step,
                    EffectStep::OuterGlow { .. }
                        | EffectStep::InnerGlow { .. }
                        | EffectStep::DualKawaseBloom { .. }
                )
            } else if lower.contains("angle") || lower.contains("bevel") {
                matches!(step, EffectStep::BevelEmboss { .. })
            } else if lower.contains("blur") || lower.contains("frost") || lower.contains("refract")
            {
                matches!(
                    step,
                    EffectStep::BackdropBlur { .. }
                        | EffectStep::DropShadow { .. }
                        | EffectStep::OpticalRefraction { .. }
                )
            } else {
                false
            };
            if hits {
                out.push(idx);
            }
        }
        out
    }

    pub fn current_params(&self) -> &BTreeMap<String, f32> {
        &self.params
    }

    /// Apply one live UDE / SPSC sample to a bound parameter, clamping to declared
    /// `[min, max]` and emitting only the affected downstream `EffectStep` indices.
    pub fn apply_stream_sample(
        &mut self,
        binding_key: &str,
        raw_value: f64,
    ) -> Option<DirtyEffectStepUpdate> {
        if !raw_value.is_finite() {
            return None;
        }
        let param_name = self.binding_to_param.get(binding_key)?.clone();
        let (min_v, max_v) = self.bounds.get(&param_name).copied()?;
        let new_value = (raw_value as f32).clamp(min_v, max_v);
        let prev = self.params.get(&param_name).copied()?;
        if (new_value - prev).abs() <= 1e-5 {
            return None;
        }
        self.params.insert(param_name.clone(), new_value);
        let dirty_step_indices = self
            .param_to_steps
            .get(&param_name)
            .cloned()
            .unwrap_or_default();
        let earliest_dirty_step = dirty_step_indices.first().copied().unwrap_or(0);
        Some(DirtyEffectStepUpdate {
            action_id: self.action_id.clone(),
            param_name,
            previous_value: prev,
            new_value,
            dirty_step_indices,
            earliest_dirty_step,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dirty_step_bridge_clamps_stream_samples_and_tracks_earliest_dirty_step() {
        let amber = find_builtin_effect_action("action.cuivre.amber_metal_active").unwrap();
        let mut bridge = EffectActionDirtyStepBridge::from_action(&amber);

        assert!(bridge.apply_stream_sample("unknown.stream", 1.0).is_none());
        assert!(
            bridge
                .apply_stream_sample("ui.active_intensity", f64::NAN)
                .is_none()
        );

        let angle_update = bridge
            .apply_stream_sample("light_angle_deg", 240.0)
            .expect("angle update expected");
        assert!(!angle_update.dirty_step_indices.is_empty());
        assert!(angle_update.earliest_dirty_step > 0);
        assert_eq!(bridge.current_params()["light_angle_deg"], 240.0);

        let clamped = bridge
            .apply_stream_sample("ui.active_intensity", 99.0)
            .expect("clamped intensity update");
        assert_eq!(clamped.new_value, 4.0);
        assert_eq!(clamped.earliest_dirty_step, 0);
    }

    #[test]
    fn builtin_effect_presets_validate_and_round_trip() {
        let presets = builtin_effect_action_presets();
        assert_eq!(presets.len(), 5);
        for spec in presets {
            spec.validate().expect("builtin preset should validate");
            let json = serde_json::to_string(&spec).expect("serialize preset");
            let decoded: EffectActionSpec =
                serde_json::from_str(&json).expect("deserialize preset");
            assert_eq!(spec, decoded);
            assert!(find_builtin_effect_action(&spec.id).is_some());
        }
    }

    #[test]
    fn outer_padding_tracks_outer_glow_shadow_and_bloom() {
        let amber = find_builtin_effect_action("action.cuivre.amber_metal_active").unwrap();
        assert_eq!(amber.outer_padding_px(), 13.0);
        let well = find_builtin_effect_action("action.cuivre.recessed_well").unwrap();
        assert_eq!(well.outer_padding_px(), 0.0);
    }

    #[test]
    fn rejects_invalid_ids_bounds_colors_and_duplicate_params() {
        let mut bad = find_builtin_effect_action("action.cuivre.obsidian_card").unwrap();
        bad.id = "Bad Uppercase ID".into();
        assert!(bad.validate().is_err());

        let mut bad_passes =
            find_builtin_effect_action("action.cuivre.amber_metal_active").unwrap();
        if let Some(EffectStep::DualKawaseBloom { passes, .. }) = bad_passes.steps.last_mut() {
            *passes = 9;
        }
        assert!(bad_passes.validate().is_err());

        let mut bad_color = find_builtin_effect_action("action.cuivre.recessed_well").unwrap();
        bad_color.steps.push(EffectStep::OuterGlow {
            color: "not-a-color".into(),
            radius_px: 4.0,
            spread_px: 0.0,
            intensity: 1.0,
            opacity: 1.0,
            blend_mode: EffectBlendMode::Additive,
        });
        assert!(bad_color.validate().is_err());

        let mut dup_param = find_builtin_effect_action("action.cuivre.obsidian_card").unwrap();
        dup_param.params.push(dup_param.params[0].clone());
        assert!(dup_param.validate().is_err());

        let mut empty_steps = find_builtin_effect_action("action.cuivre.recessed_well").unwrap();
        empty_steps.steps.clear();
        assert!(empty_steps.validate().is_err());
    }
}
