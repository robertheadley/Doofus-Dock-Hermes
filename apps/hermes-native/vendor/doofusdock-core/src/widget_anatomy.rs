//! Composable Widget Anatomy separating semantic behavior/state from SDF geometry,
//! procedural materials, lighting overrides, contact shadows, and shape-aware hit testing.
//!
//! Pure data and geometry module with zero GUI or GPU dependencies.

use crate::lighting::{
    LightingEnvironment, LightingOverride, MaterialShadingMode, ProceduralMaterialSpec,
    ProceduralShadowSpec, builtin_procedural_materials,
};
use crate::sdf::{SdfLibrary, SdfNode, SdfPrimitive, SdfValidationError};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Underlying semantic interaction model bound to any composed geometry anatomy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControlBehaviorKind {
    #[default]
    Button,
    Toggle,
    Slider,
    RotaryKnob,
    Gauge,
    PianoKey,
    RecessedDisplay,
    WindowFrame,
}

/// Interactive state passed into anatomy resolution without mutating definition specs.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ControlRuntimeState {
    pub value: f32,
    pub hovered: bool,
    pub pressed: bool,
    pub focused: bool,
    pub disabled: bool,
    pub selected: bool,
    pub phase: f32,
}

impl Default for ControlRuntimeState {
    fn default() -> Self {
        Self {
            value: 0.5,
            hovered: false,
            pressed: false,
            focused: false,
            disabled: false,
            selected: false,
            phase: 0.0,
        }
    }
}

/// State-driven transform & visual delta applied dynamically to an anatomy part.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StateDrivenTransform {
    /// `[min_deg, max_deg]` mapped linearly across `ControlRuntimeState::value` in `0.0..=1.0`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rotate_from_value_deg: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub translate_x_from_value_px: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub translate_y_from_value_px: Option<[f32; 2]>,
    #[serde(default)]
    pub pressed_elevation_delta_px: f32,
    #[serde(default)]
    pub hover_emission_boost: f32,
    #[serde(default)]
    pub selected_emission_boost: f32,
}

/// One composable structural layer inside a `WidgetAnatomySpec` (e.g. mounting well, collar, bevel cap, grip, indicator).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnatomyPartSpec {
    pub part_id: String,
    pub sdf: SdfNode,
    pub material_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material_override: Option<ProceduralMaterialSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shadow: Option<ProceduralShadowSpec>,
    #[serde(default)]
    pub elevation_px: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lighting_override: Option<LightingOverride>,
    #[serde(default)]
    pub state_transform: StateDrivenTransform,
    #[serde(default = "default_true")]
    pub hit_test_participates: bool,
    #[serde(default)]
    pub clip_to_parent: bool,
}

fn default_true() -> bool {
    true
}

/// Full data-driven control construction binding semantic role/capability/accessibility to SDF anatomy parts.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WidgetAnatomySpec {
    pub id: String,
    pub role: String,
    pub ucm_capability_id: String,
    pub accessibility_label: String,
    #[serde(default)]
    pub behavior: ControlBehaviorKind,
    #[serde(default = "default_ref_size")]
    pub reference_size_px: [f32; 2],
    pub parts: Vec<AnatomyPartSpec>,
}

fn default_ref_size() -> [f32; 2] {
    [120.0, 120.0]
}

impl WidgetAnatomySpec {
    /// Validate part uniqueness, reference size finiteness, material overrides, and embedded SDF subtrees.
    pub fn validate(&self, lib: &SdfLibrary) -> Result<(), SdfValidationError> {
        if self.id.trim().is_empty() || self.parts.is_empty() {
            return Err(SdfValidationError {
                code: "invalid_anatomy",
                detail: "WidgetAnatomySpec requires non-empty id and >= 1 part".into(),
            });
        }
        if !self
            .reference_size_px
            .iter()
            .all(|v| v.is_finite() && *v > 0.0)
        {
            return Err(SdfValidationError {
                code: "invalid_anatomy_size",
                detail: "WidgetAnatomySpec reference_size_px must be positive and finite".into(),
            });
        }
        let mut seen = BTreeSet::new();
        for part in &self.parts {
            if part.part_id.trim().is_empty() || !seen.insert(part.part_id.clone()) {
                return Err(SdfValidationError {
                    code: "duplicate_part_id",
                    detail: format!("Duplicate or empty part_id '{}'", part.part_id),
                });
            }
            part.sdf.validate(lib)?;
            if let Some(ref mat) = part.material_override
                && let Err(e) = mat.validate()
            {
                return Err(SdfValidationError {
                    code: "invalid_part_material",
                    detail: e,
                });
            }
        }
        Ok(())
    }

    /// Resolve a part's live SDF with state-driven rotation/translation applied.
    pub fn resolve_part_sdf(part: &AnatomyPartSpec, state: ControlRuntimeState) -> SdfNode {
        let v = state.value.clamp(0.0, 1.0);
        let rot = part
            .state_transform
            .rotate_from_value_deg
            .map(|[a, b]| a + (b - a) * v)
            .unwrap_or(0.0);
        let tx = part
            .state_transform
            .translate_x_from_value_px
            .map(|[a, b]| a + (b - a) * v)
            .unwrap_or(0.0);
        let ty = part
            .state_transform
            .translate_y_from_value_px
            .map(|[a, b]| a + (b - a) * v)
            .unwrap_or(0.0);
        if rot.abs() <= 1e-4 && tx.abs() <= 1e-4 && ty.abs() <= 1e-4 {
            part.sdf.clone()
        } else {
            SdfNode::Transform {
                child: Box::new(part.sdf.clone()),
                translate: [tx, ty],
                rotate_deg: rot,
                scale: 1.0,
            }
        }
    }

    /// Resolve a part's live material with hover/selected emission boosts and disabled attenuation.
    pub fn resolve_part_material(
        part: &AnatomyPartSpec,
        materials: &BTreeMap<String, ProceduralMaterialSpec>,
        state: ControlRuntimeState,
    ) -> ProceduralMaterialSpec {
        let mut mat = part
            .material_override
            .clone()
            .or_else(|| materials.get(&part.material_id).cloned())
            .or_else(|| {
                builtin_procedural_materials()
                    .into_iter()
                    .find(|m| m.id == part.material_id)
            })
            .unwrap_or_default();
        if state.hovered {
            mat.emission_strength += part.state_transform.hover_emission_boost.max(0.0);
        }
        if state.selected
            || (state.value > 0.5 && part.state_transform.selected_emission_boost > 0.0)
        {
            mat.emission_strength += part.state_transform.selected_emission_boost.max(0.0);
        }
        if state.disabled {
            mat.opacity *= 0.55;
            mat.emission_strength *= 0.2;
        }
        mat
    }

    /// Resolve effective lighting for a single part given the parent environment.
    pub fn resolve_part_lighting(
        part: &AnatomyPartSpec,
        parent: &LightingEnvironment,
    ) -> LightingEnvironment {
        match &part.lighting_override {
            Some(ov) => parent.resolve_override(ov),
            None => parent.clone(),
        }
    }

    /// Shape-aware hit test across all interactive parts in local control coordinates (`0,0` center).
    pub fn hit_test(
        &self,
        local_point: [f32; 2],
        state: ControlRuntimeState,
        lib: &SdfLibrary,
    ) -> bool {
        if state.disabled {
            return false;
        }
        self.parts
            .iter()
            .filter(|p| p.hit_test_participates)
            .any(|p| Self::resolve_part_sdf(p, state).hit_test(local_point, 1.0, lib))
    }
}

/// Eight canonical data-driven control anatomies proving buttons, knobs, sliders, switches,
/// gauges, keys, displays, and window frames are constructed solely from composable SDF parts.
pub fn builtin_widget_anatomies() -> Vec<WidgetAnatomySpec> {
    vec![
        // 1. Synthesizer rotary knob: recessed mounting surface, metallic collar, beveled face,
        // polar repeated grip flutes, radial ticks, rotating indicator needle & contact shadow.
        WidgetAnatomySpec {
            id: "synth_knob".into(),
            role: "rotary_knob".into(),
            ucm_capability_id: "ui.rotary_dial".into(),
            accessibility_label: "Synthesizer Rotary Knob".into(),
            behavior: ControlBehaviorKind::RotaryKnob,
            reference_size_px: [128.0, 128.0],
            parts: vec![
                AnatomyPartSpec {
                    part_id: "recessed_well".into(),
                    sdf: SdfNode::Primitive(SdfPrimitive::Circle { radius: 46.0 }),
                    material_id: "brushed_obsidian".into(),
                    material_override: None,
                    shadow: Some(ProceduralShadowSpec {
                        inner_shadow: true,
                        elevation_px: -6.0,
                        softness: 1.1,
                        opacity: 0.65,
                        ..Default::default()
                    }),
                    elevation_px: -6.0,
                    lighting_override: None,
                    state_transform: StateDrivenTransform::default(),
                    hit_test_participates: false,
                    clip_to_parent: false,
                },
                AnatomyPartSpec {
                    part_id: "radial_ticks".into(),
                    sdf: SdfNode::RepeatPolar {
                        child: Box::new(SdfNode::Primitive(SdfPrimitive::Capsule {
                            a: [-2.0, 0.0],
                            b: [3.0, 0.0],
                            radius: 1.2,
                        })),
                        count: 16,
                        radius_offset: 53.0,
                    },
                    material_id: "brushed_aluminum".into(),
                    material_override: Some(ProceduralMaterialSpec {
                        id: "tick_amber".into(),
                        base_color: "#D8A64A".into(),
                        secondary_color: Some("#8A6420".into()),
                        emission_color: "#F5B841".into(),
                        emission_strength: 0.25,
                        ..ProceduralMaterialSpec::default()
                    }),
                    shadow: None,
                    elevation_px: 1.0,
                    lighting_override: None,
                    state_transform: StateDrivenTransform::default(),
                    hit_test_participates: false,
                    clip_to_parent: false,
                },
                AnatomyPartSpec {
                    part_id: "metallic_collar".into(),
                    sdf: SdfNode::Primitive(SdfPrimitive::Ring {
                        radius: 40.0,
                        thickness: 6.0,
                    }),
                    material_id: "polished_brass".into(),
                    material_override: None,
                    shadow: Some(ProceduralShadowSpec {
                        elevation_px: 5.0,
                        layers: 3,
                        opacity: 0.50,
                        ..Default::default()
                    }),
                    elevation_px: 4.0,
                    lighting_override: None,
                    state_transform: StateDrivenTransform::default(),
                    hit_test_participates: true,
                    clip_to_parent: false,
                },
                AnatomyPartSpec {
                    part_id: "knurled_cap".into(),
                    sdf: SdfNode::Subtraction {
                        base: Box::new(SdfNode::Primitive(SdfPrimitive::Circle { radius: 34.0 })),
                        cut: Box::new(SdfNode::RepeatPolar {
                            child: Box::new(SdfNode::Primitive(SdfPrimitive::Circle {
                                radius: 2.2,
                            })),
                            count: 18,
                            radius_offset: 34.5,
                        }),
                    },
                    material_id: "brushed_obsidian".into(),
                    material_override: None,
                    shadow: Some(ProceduralShadowSpec {
                        elevation_px: 10.0,
                        layers: 5,
                        opacity: 0.58,
                        contact_shadow: true,
                        ambient_shadow: true,
                        ..Default::default()
                    }),
                    elevation_px: 10.0,
                    lighting_override: None,
                    state_transform: StateDrivenTransform {
                        pressed_elevation_delta_px: -2.0,
                        hover_emission_boost: 0.12,
                        ..Default::default()
                    },
                    hit_test_participates: true,
                    clip_to_parent: false,
                },
                AnatomyPartSpec {
                    part_id: "indicator_pointer".into(),
                    sdf: SdfNode::Primitive(SdfPrimitive::Capsule {
                        a: [0.0, -10.0],
                        b: [0.0, -28.0],
                        radius: 2.2,
                    }),
                    material_id: "polished_brass".into(),
                    material_override: Some(ProceduralMaterialSpec {
                        id: "knob_indicator_glow".into(),
                        base_color: "#FAD173".into(),
                        secondary_color: Some("#C58B2B".into()),
                        emission_color: "#FFBC42".into(),
                        emission_strength: 0.45,
                        metallic: 0.25,
                        roughness: 0.22,
                        ..ProceduralMaterialSpec::default()
                    }),
                    shadow: None,
                    elevation_px: 12.0,
                    lighting_override: None,
                    state_transform: StateDrivenTransform {
                        rotate_from_value_deg: Some([-135.0, 135.0]),
                        hover_emission_boost: 0.25,
                        ..Default::default()
                    },
                    hit_test_participates: false,
                    clip_to_parent: false,
                },
            ],
        },
        // 2. Tactile Beveled Button
        WidgetAnatomySpec {
            id: "tactile_button".into(),
            role: "button".into(),
            ucm_capability_id: "ui.button".into(),
            accessibility_label: "Tactile Metallic Button".into(),
            behavior: ControlBehaviorKind::Button,
            reference_size_px: [148.0, 56.0],
            parts: vec![
                AnatomyPartSpec {
                    part_id: "housing_bezel".into(),
                    sdf: SdfNode::Primitive(SdfPrimitive::RoundedRect {
                        half_extents: [64.0, 22.0],
                        radius: 8.0,
                    }),
                    material_id: "brushed_obsidian".into(),
                    material_override: None,
                    shadow: Some(ProceduralShadowSpec {
                        inner_shadow: true,
                        elevation_px: -4.0,
                        ..Default::default()
                    }),
                    elevation_px: -3.0,
                    lighting_override: None,
                    state_transform: StateDrivenTransform::default(),
                    hit_test_participates: false,
                    clip_to_parent: false,
                },
                AnatomyPartSpec {
                    part_id: "button_cap".into(),
                    sdf: SdfNode::Primitive(SdfPrimitive::RoundedRect {
                        half_extents: [58.0, 17.0],
                        radius: 6.0,
                    }),
                    material_id: "brushed_brass".into(),
                    material_override: None,
                    shadow: Some(ProceduralShadowSpec {
                        elevation_px: 8.0,
                        layers: 4,
                        opacity: 0.55,
                        ..Default::default()
                    }),
                    elevation_px: 8.0,
                    lighting_override: None,
                    state_transform: StateDrivenTransform {
                        pressed_elevation_delta_px: -5.0,
                        hover_emission_boost: 0.14,
                        selected_emission_boost: 0.22,
                        ..Default::default()
                    },
                    hit_test_participates: true,
                    clip_to_parent: false,
                },
            ],
        },
        // 3. Hardware Slider Fader
        WidgetAnatomySpec {
            id: "hardware_slider".into(),
            role: "slider".into(),
            ucm_capability_id: "ui.slider".into(),
            accessibility_label: "Hardware Channel Fader".into(),
            behavior: ControlBehaviorKind::Slider,
            reference_size_px: [176.0, 56.0],
            parts: vec![
                AnatomyPartSpec {
                    part_id: "track_slot".into(),
                    sdf: SdfNode::Primitive(SdfPrimitive::Capsule {
                        a: [-66.0, 0.0],
                        b: [66.0, 0.0],
                        radius: 5.5,
                    }),
                    material_id: "rubber".into(),
                    material_override: None,
                    shadow: Some(ProceduralShadowSpec {
                        inner_shadow: true,
                        elevation_px: -5.0,
                        opacity: 0.72,
                        ..Default::default()
                    }),
                    elevation_px: -5.0,
                    lighting_override: None,
                    state_transform: StateDrivenTransform::default(),
                    hit_test_participates: true,
                    clip_to_parent: false,
                },
                AnatomyPartSpec {
                    part_id: "fader_cap".into(),
                    sdf: SdfNode::Primitive(SdfPrimitive::RoundedRect {
                        half_extents: [14.0, 18.0],
                        radius: 4.0,
                    }),
                    material_id: "brushed_aluminum".into(),
                    material_override: None,
                    shadow: Some(ProceduralShadowSpec {
                        elevation_px: 10.0,
                        layers: 5,
                        opacity: 0.55,
                        ..Default::default()
                    }),
                    elevation_px: 10.0,
                    lighting_override: None,
                    state_transform: StateDrivenTransform {
                        translate_x_from_value_px: Some([-54.0, 54.0]),
                        pressed_elevation_delta_px: -2.0,
                        hover_emission_boost: 0.10,
                        ..Default::default()
                    },
                    hit_test_participates: true,
                    clip_to_parent: false,
                },
                AnatomyPartSpec {
                    part_id: "fader_groove".into(),
                    sdf: SdfNode::Primitive(SdfPrimitive::Segment {
                        a: [0.0, -11.0],
                        b: [0.0, 11.0],
                        thickness: 2.4,
                    }),
                    material_id: "rubber".into(),
                    material_override: None,
                    shadow: None,
                    elevation_px: 11.0,
                    lighting_override: None,
                    state_transform: StateDrivenTransform {
                        translate_x_from_value_px: Some([-54.0, 54.0]),
                        ..Default::default()
                    },
                    hit_test_participates: false,
                    clip_to_parent: false,
                },
            ],
        },
        // 4. Toggle Switch
        WidgetAnatomySpec {
            id: "toggle_switch".into(),
            role: "toggle".into(),
            ucm_capability_id: "ui.checkbox".into(),
            accessibility_label: "Pill Toggle Switch".into(),
            behavior: ControlBehaviorKind::Toggle,
            reference_size_px: [120.0, 60.0],
            parts: vec![
                AnatomyPartSpec {
                    part_id: "switch_track".into(),
                    sdf: SdfNode::Primitive(SdfPrimitive::Capsule {
                        a: [-24.0, 0.0],
                        b: [24.0, 0.0],
                        radius: 17.0,
                    }),
                    material_id: "matte_plastic".into(),
                    material_override: Some(ProceduralMaterialSpec {
                        id: "toggle_track_lit".into(),
                        base_color: "#222933".into(),
                        secondary_color: Some("#151A22".into()),
                        emission_color: "#43C8DA".into(),
                        emission_strength: 0.04,
                        ..ProceduralMaterialSpec::default()
                    }),
                    shadow: Some(ProceduralShadowSpec {
                        inner_shadow: true,
                        elevation_px: -5.0,
                        opacity: 0.65,
                        ..Default::default()
                    }),
                    elevation_px: -5.0,
                    lighting_override: None,
                    state_transform: StateDrivenTransform {
                        selected_emission_boost: 0.32,
                        ..Default::default()
                    },
                    hit_test_participates: true,
                    clip_to_parent: false,
                },
                AnatomyPartSpec {
                    part_id: "switch_puck".into(),
                    sdf: SdfNode::Primitive(SdfPrimitive::Circle { radius: 13.0 }),
                    material_id: "chrome".into(),
                    material_override: None,
                    shadow: Some(ProceduralShadowSpec {
                        elevation_px: 7.0,
                        layers: 4,
                        opacity: 0.55,
                        ..Default::default()
                    }),
                    elevation_px: 7.0,
                    lighting_override: None,
                    state_transform: StateDrivenTransform {
                        translate_x_from_value_px: Some([-22.0, 22.0]),
                        hover_emission_boost: 0.08,
                        ..Default::default()
                    },
                    hit_test_participates: true,
                    clip_to_parent: false,
                },
            ],
        },
        // 5. Radial Instrument Gauge
        WidgetAnatomySpec {
            id: "instrument_gauge".into(),
            role: "meter_gauge".into(),
            ucm_capability_id: "ui.level_meter".into(),
            accessibility_label: "Radial Instrument Gauge".into(),
            behavior: ControlBehaviorKind::Gauge,
            reference_size_px: [128.0, 128.0],
            parts: vec![
                AnatomyPartSpec {
                    part_id: "bezel_ring".into(),
                    sdf: SdfNode::Primitive(SdfPrimitive::Ring {
                        radius: 49.0,
                        thickness: 8.0,
                    }),
                    material_id: "brushed_aluminum".into(),
                    material_override: None,
                    shadow: Some(ProceduralShadowSpec {
                        elevation_px: 6.0,
                        layers: 4,
                        opacity: 0.5,
                        ..Default::default()
                    }),
                    elevation_px: 6.0,
                    lighting_override: None,
                    state_transform: StateDrivenTransform::default(),
                    hit_test_participates: true,
                    clip_to_parent: false,
                },
                AnatomyPartSpec {
                    part_id: "dial_well".into(),
                    sdf: SdfNode::Primitive(SdfPrimitive::Circle { radius: 44.0 }),
                    material_id: "brushed_obsidian".into(),
                    material_override: None,
                    shadow: Some(ProceduralShadowSpec {
                        inner_shadow: true,
                        elevation_px: -6.0,
                        opacity: 0.7,
                        ..Default::default()
                    }),
                    elevation_px: -5.0,
                    lighting_override: None,
                    state_transform: StateDrivenTransform::default(),
                    hit_test_participates: true,
                    clip_to_parent: false,
                },
                AnatomyPartSpec {
                    part_id: "gauge_arc".into(),
                    sdf: SdfNode::Primitive(SdfPrimitive::Arc {
                        radius: 34.0,
                        start_angle_deg: 135.0,
                        sweep_angle_deg: 270.0,
                        thickness: 6.0,
                    }),
                    material_id: "brushed_brass".into(),
                    material_override: Some(ProceduralMaterialSpec {
                        id: "gauge_cyan_arc".into(),
                        base_color: "#43C8DA".into(),
                        secondary_color: Some("#1D6C7D".into()),
                        emission_color: "#52E0F0".into(),
                        emission_strength: 0.48,
                        ..ProceduralMaterialSpec::default()
                    }),
                    shadow: None,
                    elevation_px: 0.0,
                    lighting_override: None,
                    state_transform: StateDrivenTransform::default(),
                    hit_test_participates: false,
                    clip_to_parent: false,
                },
                AnatomyPartSpec {
                    part_id: "needle".into(),
                    sdf: SdfNode::Primitive(SdfPrimitive::Capsule {
                        a: [0.0, 4.0],
                        b: [0.0, -30.0],
                        radius: 2.0,
                    }),
                    material_id: "polished_brass".into(),
                    material_override: Some(ProceduralMaterialSpec {
                        id: "needle_orange".into(),
                        base_color: "#F59E28".into(),
                        secondary_color: Some("#B05A14".into()),
                        emission_color: "#FFAD42".into(),
                        emission_strength: 0.35,
                        ..ProceduralMaterialSpec::default()
                    }),
                    shadow: None,
                    elevation_px: 3.0,
                    lighting_override: None,
                    state_transform: StateDrivenTransform {
                        rotate_from_value_deg: Some([-125.0, 125.0]),
                        ..Default::default()
                    },
                    hit_test_participates: false,
                    clip_to_parent: false,
                },
            ],
        },
        // 6. Sculpted Piano Key
        WidgetAnatomySpec {
            id: "piano_key".into(),
            role: "piano_key".into(),
            ucm_capability_id: "ui.piano_keyboard".into(),
            accessibility_label: "Sculpted Ivory Piano Key".into(),
            behavior: ControlBehaviorKind::PianoKey,
            reference_size_px: [96.0, 128.0],
            parts: vec![
                AnatomyPartSpec {
                    part_id: "key_bed".into(),
                    sdf: SdfNode::Primitive(SdfPrimitive::RoundedRect {
                        half_extents: [36.0, 56.0],
                        radius: 4.0,
                    }),
                    material_id: "brushed_obsidian".into(),
                    material_override: None,
                    shadow: Some(ProceduralShadowSpec {
                        inner_shadow: true,
                        elevation_px: -5.0,
                        ..Default::default()
                    }),
                    elevation_px: -4.0,
                    lighting_override: None,
                    state_transform: StateDrivenTransform::default(),
                    hit_test_participates: false,
                    clip_to_parent: false,
                },
                AnatomyPartSpec {
                    part_id: "white_key_cap".into(),
                    sdf: SdfNode::Primitive(SdfPrimitive::IndependentRoundedRect {
                        half_extents: [28.0, 48.0],
                        radii: [2.0, 2.0, 6.0, 6.0],
                    }),
                    material_id: "ceramic".into(),
                    material_override: Some(ProceduralMaterialSpec {
                        id: "piano_ivory_acrylic".into(),
                        base_color: "#F4F6F9".into(),
                        secondary_color: Some("#D4DAE3".into()),
                        roughness: 0.16,
                        metallic: 0.04,
                        specular_strength: 0.85,
                        bevel_width_px: 4.5,
                        bevel_depth_px: 2.2,
                        emission_color: "#F5B841".into(),
                        emission_strength: 0.0,
                        ..ProceduralMaterialSpec::default()
                    }),
                    shadow: Some(ProceduralShadowSpec {
                        elevation_px: 7.0,
                        layers: 4,
                        opacity: 0.45,
                        ..Default::default()
                    }),
                    elevation_px: 7.0,
                    lighting_override: None,
                    state_transform: StateDrivenTransform {
                        pressed_elevation_delta_px: -4.0,
                        hover_emission_boost: 0.06,
                        selected_emission_boost: 0.35,
                        ..Default::default()
                    },
                    hit_test_participates: true,
                    clip_to_parent: false,
                },
            ],
        },
        // 7. Recessed Glass/OLED Display
        WidgetAnatomySpec {
            id: "recessed_display".into(),
            role: "display".into(),
            ucm_capability_id: "ui.audio.spectrum".into(),
            accessibility_label: "Recessed Instrument Display".into(),
            behavior: ControlBehaviorKind::RecessedDisplay,
            reference_size_px: [168.0, 96.0],
            parts: vec![
                AnatomyPartSpec {
                    part_id: "display_frame".into(),
                    sdf: SdfNode::Primitive(SdfPrimitive::RoundedRect {
                        half_extents: [74.0, 38.0],
                        radius: 8.0,
                    }),
                    material_id: "brushed_obsidian".into(),
                    material_override: None,
                    shadow: Some(ProceduralShadowSpec {
                        elevation_px: 4.0,
                        layers: 3,
                        ..Default::default()
                    }),
                    elevation_px: 4.0,
                    lighting_override: None,
                    state_transform: StateDrivenTransform::default(),
                    hit_test_participates: true,
                    clip_to_parent: false,
                },
                AnatomyPartSpec {
                    part_id: "oled_cavity".into(),
                    sdf: SdfNode::Primitive(SdfPrimitive::RoundedRect {
                        half_extents: [66.0, 30.0],
                        radius: 5.0,
                    }),
                    material_id: "glass".into(),
                    material_override: Some(ProceduralMaterialSpec {
                        id: "oled_phosphor_glass".into(),
                        base_color: "#0E202B".into(),
                        secondary_color: Some("#071118".into()),
                        roughness: 0.12,
                        specular_strength: 0.92,
                        reflectivity: 0.78,
                        opacity: 0.92,
                        emission_color: "#33B8CE".into(),
                        emission_strength: 0.22,
                        shading_mode: MaterialShadingMode::Glass,
                        ..ProceduralMaterialSpec::default()
                    }),
                    shadow: Some(ProceduralShadowSpec {
                        inner_shadow: true,
                        elevation_px: -8.0,
                        opacity: 0.80,
                        ..Default::default()
                    }),
                    elevation_px: -8.0,
                    lighting_override: None,
                    state_transform: StateDrivenTransform::default(),
                    hit_test_participates: true,
                    clip_to_parent: false,
                },
            ],
        },
        // 8. Custom Chamfered Window Frame
        WidgetAnatomySpec {
            id: "custom_window_frame".into(),
            role: "window_frame".into(),
            ucm_capability_id: "ui.window.control".into(),
            accessibility_label: "Custom Procedural Window Frame".into(),
            behavior: ControlBehaviorKind::WindowFrame,
            reference_size_px: [168.0, 112.0],
            parts: vec![
                AnatomyPartSpec {
                    part_id: "outer_chassis".into(),
                    sdf: SdfNode::Primitive(SdfPrimitive::Squircle {
                        half_extents: [74.0, 46.0],
                        exponent: 5.0,
                    }),
                    material_id: "painted_metal".into(),
                    material_override: None,
                    shadow: Some(ProceduralShadowSpec {
                        elevation_px: 14.0,
                        layers: 6,
                        opacity: 0.58,
                        ..Default::default()
                    }),
                    elevation_px: 14.0,
                    lighting_override: None,
                    state_transform: StateDrivenTransform::default(),
                    hit_test_participates: true,
                    clip_to_parent: false,
                },
                AnatomyPartSpec {
                    part_id: "corner_fasteners".into(),
                    sdf: SdfNode::RepeatGrid {
                        child: Box::new(SdfNode::Primitive(SdfPrimitive::Circle { radius: 3.5 })),
                        spacing: [122.0, 68.0],
                        count: [2, 2],
                    },
                    material_id: "chrome".into(),
                    material_override: None,
                    shadow: None,
                    elevation_px: 15.0,
                    lighting_override: None,
                    state_transform: StateDrivenTransform::default(),
                    hit_test_participates: false,
                    clip_to_parent: false,
                },
            ],
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_eight_builtin_widget_anatomies_validate_and_hit_test() {
        let lib = SdfLibrary::new();
        let anatomies = builtin_widget_anatomies();
        assert_eq!(anatomies.len(), 8);
        for spec in &anatomies {
            spec.validate(&lib).expect("anatomy should validate");
            let state = ControlRuntimeState::default();
            assert!(
                spec.hit_test([0.0, 0.0], state, &lib),
                "expected center hit for {}",
                spec.id
            );
            assert!(
                !spec.hit_test([500.0, 500.0], state, &lib),
                "expected far miss for {}",
                spec.id
            );
        }
    }
}
