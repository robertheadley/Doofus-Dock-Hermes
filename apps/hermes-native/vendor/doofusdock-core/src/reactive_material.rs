//! Toolkit-independent reactive material and lighting property bindings.
//!
//! Resolves declarative bindings from UI interaction states, theme tokens,
//! time, pointer position, and audio levels onto `ProceduralMaterialSpec`
//! and `LightingEnvironment` without recompiling shaders or duplicating UDE.

use crate::lighting::{LightingEnvironment, ProceduralMaterialSpec};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Input stream or interaction signal driving a material/light binding.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", content = "key", rename_all = "snake_case")]
pub enum MaterialBindingSource {
    Hover,
    Pressed,
    Focused,
    Selected,
    Disabled,
    Dragging,
    WindowActive,
    ThemeToken(String),
    TimeSec,
    PointerXNorm,
    PointerYNorm,
    AudioAmplitude,
    AudioBand(u8),
    AppStateFloat(String),
}

/// Target material or light parameter modulated by a reactive binding.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MaterialTargetProperty {
    Roughness,
    Metallic,
    SheenIntensity,
    Clearcoat,
    Iridescence,
    EmissionStrength,
    Opacity,
    Transmission,
    Ior,
    RefractionStrength,
    HeightStrength,
    TexturePhase,
    LightAzimuthDeg,
    LightElevationDeg,
    LightIntensity,
}

/// Declarative bounded reactive binding from a source signal to a target parameter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialBindingSpec {
    pub source: MaterialBindingSource,
    pub target: MaterialTargetProperty,
    pub min_value: f32,
    pub max_value: f32,
    #[serde(default = "default_curve")]
    pub curve_exponent: f32,
    #[serde(default = "default_true")]
    pub respect_reduced_motion: bool,
}

fn default_curve() -> f32 {
    1.0
}
fn default_true() -> bool {
    true
}

impl MaterialBindingSpec {
    pub fn validate(&self) -> Result<(), String> {
        if !self.min_value.is_finite()
            || !self.max_value.is_finite()
            || !self.curve_exponent.is_finite()
            || !(0.1..=8.0).contains(&self.curve_exponent)
        {
            return Err("MaterialBindingSpec has nonfinite or out-of-range bounds".into());
        }
        Ok(())
    }
}

/// State-specific material variations declarable on components and theme specs.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StateMaterialVariation {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hover: Option<ProceduralMaterialSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pressed: Option<ProceduralMaterialSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focused: Option<ProceduralMaterialSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub selected: Option<ProceduralMaterialSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disabled: Option<ProceduralMaterialSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dragging: Option<ProceduralMaterialSpec>,
}

/// Host/application snapshot of current reactive values evaluated deterministically.
#[derive(Clone, Debug, PartialEq)]
pub struct ReactiveMaterialInputs {
    pub hovered: bool,
    pub pressed: bool,
    pub focused: bool,
    pub selected: bool,
    pub disabled: bool,
    pub dragging: bool,
    pub window_active: bool,
    pub time_sec: f32,
    pub pointer_norm: [f32; 2],
    pub audio_amplitude: f32,
    pub audio_bands: [f32; 3],
    pub theme_floats: BTreeMap<String, f32>,
    pub app_floats: BTreeMap<String, f32>,
    pub reduced_motion: bool,
}

impl Default for ReactiveMaterialInputs {
    fn default() -> Self {
        Self {
            hovered: false,
            pressed: false,
            focused: false,
            selected: false,
            disabled: false,
            dragging: false,
            window_active: true,
            time_sec: 0.0,
            pointer_norm: [0.5, 0.5],
            audio_amplitude: 0.0,
            audio_bands: [0.0; 3],
            theme_floats: BTreeMap::new(),
            app_floats: BTreeMap::new(),
            reduced_motion: false,
        }
    }
}

fn sample_source(
    source: &MaterialBindingSource,
    inputs: &ReactiveMaterialInputs,
    respect_rm: bool,
) -> f32 {
    match source {
        MaterialBindingSource::Hover => {
            if inputs.hovered {
                1.0
            } else {
                0.0
            }
        }
        MaterialBindingSource::Pressed => {
            if inputs.pressed {
                1.0
            } else {
                0.0
            }
        }
        MaterialBindingSource::Focused => {
            if inputs.focused {
                1.0
            } else {
                0.0
            }
        }
        MaterialBindingSource::Selected => {
            if inputs.selected {
                1.0
            } else {
                0.0
            }
        }
        MaterialBindingSource::Disabled => {
            if inputs.disabled {
                1.0
            } else {
                0.0
            }
        }
        MaterialBindingSource::Dragging => {
            if inputs.dragging {
                1.0
            } else {
                0.0
            }
        }
        MaterialBindingSource::WindowActive => {
            if inputs.window_active {
                1.0
            } else {
                0.0
            }
        }
        MaterialBindingSource::ThemeToken(k) => inputs
            .theme_floats
            .get(k)
            .copied()
            .unwrap_or(0.0)
            .clamp(0.0, 1.0),
        MaterialBindingSource::TimeSec => {
            if inputs.reduced_motion && respect_rm {
                0.0
            } else {
                (inputs.time_sec * 1.5).sin() * 0.5 + 0.5
            }
        }
        MaterialBindingSource::PointerXNorm => inputs.pointer_norm[0].clamp(0.0, 1.0),
        MaterialBindingSource::PointerYNorm => inputs.pointer_norm[1].clamp(0.0, 1.0),
        MaterialBindingSource::AudioAmplitude => {
            if inputs.reduced_motion && respect_rm {
                0.0
            } else {
                inputs.audio_amplitude.clamp(0.0, 1.0)
            }
        }
        MaterialBindingSource::AudioBand(idx) => {
            if inputs.reduced_motion && respect_rm {
                0.0
            } else {
                inputs.audio_bands[usize::from(*idx).min(2)].clamp(0.0, 1.0)
            }
        }
        MaterialBindingSource::AppStateFloat(k) => inputs
            .app_floats
            .get(k)
            .copied()
            .unwrap_or(0.0)
            .clamp(0.0, 1.0),
    }
}

/// Apply all declarative reactive bindings onto cloned material & lighting specs deterministically.
pub fn apply_reactive_material_bindings(
    base_mat: &ProceduralMaterialSpec,
    base_env: &LightingEnvironment,
    bindings: &[MaterialBindingSpec],
    inputs: &ReactiveMaterialInputs,
) -> (ProceduralMaterialSpec, LightingEnvironment) {
    let mut mat = base_mat.clone();
    let mut env = base_env.clone();

    for b in bindings {
        if b.validate().is_err() {
            continue;
        }
        let raw = sample_source(&b.source, inputs, b.respect_reduced_motion).clamp(0.0, 1.0);
        let t = raw.powf(b.curve_exponent);
        let val = b.min_value + (b.max_value - b.min_value) * t;
        match b.target {
            MaterialTargetProperty::Roughness => mat.roughness = val.clamp(0.04, 1.0),
            MaterialTargetProperty::Metallic => mat.metallic = val.clamp(0.0, 1.0),
            MaterialTargetProperty::SheenIntensity => mat.sheen_intensity = val.clamp(0.0, 2.0),
            MaterialTargetProperty::Clearcoat => mat.clearcoat = val.clamp(0.0, 1.0),
            MaterialTargetProperty::Iridescence => mat.iridescence = val.clamp(0.0, 1.0),
            MaterialTargetProperty::EmissionStrength => mat.emission_strength = val.clamp(0.0, 8.0),
            MaterialTargetProperty::Opacity => mat.opacity = val.clamp(0.0, 1.0),
            MaterialTargetProperty::Transmission => mat.transmission = val.clamp(0.0, 1.0),
            MaterialTargetProperty::Ior => mat.ior = val.clamp(1.0, 2.6),
            MaterialTargetProperty::RefractionStrength => {
                if let Some(ref mut opt) = mat.optical {
                    opt.refraction_strength = val.clamp(0.0, 64.0);
                }
            }
            MaterialTargetProperty::HeightStrength => {
                if let Some(ref mut hm) = mat.height_map {
                    hm.strength = val.clamp(0.0, 4.0);
                }
            }
            MaterialTargetProperty::TexturePhase => {
                if let Some(ref mut tex) = mat.procedural_texture
                    && let Some(first) = tex.layers.first_mut()
                {
                    first.phase = val;
                }
            }
            MaterialTargetProperty::LightAzimuthDeg => {
                if let Some(first) = env.lights.first_mut() {
                    first.azimuth_deg = val.rem_euclid(360.0);
                }
            }
            MaterialTargetProperty::LightElevationDeg => {
                if let Some(first) = env.lights.first_mut() {
                    first.elevation_deg = val.clamp(5.0, 89.0);
                }
            }
            MaterialTargetProperty::LightIntensity => {
                if let Some(first) = env.lights.first_mut() {
                    first.intensity = val.clamp(0.0, 8.0);
                }
            }
        }
    }
    (mat, env)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reactive_bindings_modulate_pbr_and_respect_reduced_motion() {
        let base_mat = ProceduralMaterialSpec::default();
        let base_env = LightingEnvironment::default();
        let bindings = vec![
            MaterialBindingSpec {
                source: MaterialBindingSource::Hover,
                target: MaterialTargetProperty::SheenIntensity,
                min_value: 0.1,
                max_value: 0.85,
                curve_exponent: 1.0,
                respect_reduced_motion: true,
            },
            MaterialBindingSpec {
                source: MaterialBindingSource::AudioAmplitude,
                target: MaterialTargetProperty::EmissionStrength,
                min_value: 0.0,
                max_value: 2.0,
                curve_exponent: 1.0,
                respect_reduced_motion: true,
            },
            MaterialBindingSpec {
                source: MaterialBindingSource::PointerXNorm,
                target: MaterialTargetProperty::LightAzimuthDeg,
                min_value: 180.0,
                max_value: 360.0,
                curve_exponent: 1.0,
                respect_reduced_motion: true,
            },
        ];

        let active_inputs = ReactiveMaterialInputs {
            hovered: true,
            audio_amplitude: 0.5,
            pointer_norm: [0.5, 0.5],
            reduced_motion: false,
            ..Default::default()
        };
        let (mat_a, env_a) =
            apply_reactive_material_bindings(&base_mat, &base_env, &bindings, &active_inputs);
        assert!((mat_a.sheen_intensity - 0.85).abs() < 1e-4);
        assert!((mat_a.emission_strength - 1.0).abs() < 1e-4);
        assert!((env_a.lights[0].azimuth_deg - 270.0).abs() < 1e-4);

        let rm_inputs = ReactiveMaterialInputs {
            reduced_motion: true,
            ..active_inputs
        };
        let (mat_rm, _) =
            apply_reactive_material_bindings(&base_mat, &base_env, &bindings, &rm_inputs);
        assert!((mat_rm.emission_strength - 0.0).abs() < 1e-4);
    }
}
