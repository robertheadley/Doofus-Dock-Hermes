//! Toolkit-independent 2D Vector Canvas and embedded 3D Viewport contracts
//! for CUIVRÉ / HTML5 Canvas parity (`EFFECT_ACTION_PIPELINE_RFC.md` Phase 3).
//!
//! Pure data contracts and validators with zero GUI or GPU dependencies.

use serde::{Deserialize, Serialize};

pub const VECTOR_CANVAS_SCHEMA_VERSION: u32 = 1;
pub const MAX_VECTOR_CANVAS_PRIMITIVES: usize = 2048;
pub const MAX_VECTOR_POINTS_PER_PRIMITIVE: usize = 1024;

/// Stroke styling for paths, grids, and curves inside a [`VectorCanvasSpec`].
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VectorStrokeStyle {
    pub color: String,
    pub width_px: f32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dash_pattern_px: Vec<f32>,
    #[serde(default)]
    pub glow_radius_px: f32,
    #[serde(default)]
    pub glow_opacity: f32,
}

impl Default for VectorStrokeStyle {
    fn default() -> Self {
        Self {
            color: "#F59E28".into(),
            width_px: 1.5,
            dash_pattern_px: Vec::new(),
            glow_radius_px: 0.0,
            glow_opacity: 0.0,
        }
    }
}

/// Hardware/software-renderable 2D primitive using normalized `0.0..=1.0` canvas coordinates.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum VectorCanvasPrimitive {
    DashedGrid {
        cols: u32,
        rows: u32,
        stroke: VectorStrokeStyle,
    },
    Polyline {
        points_norm: Vec<[f32; 2]>,
        #[serde(default)]
        closed: bool,
        stroke: VectorStrokeStyle,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fill_gradient_top: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        fill_gradient_bottom: Option<String>,
    },
    CubicCurve {
        p0: [f32; 2],
        c1: [f32; 2],
        c2: [f32; 2],
        p3: [f32; 2],
        subdivisions: u16,
        stroke: VectorStrokeStyle,
    },
    PhosphorTrace {
        samples_norm: Vec<[f32; 2]>,
        core_color: String,
        halo_color: String,
        core_width_px: f32,
        halo_width_px: f32,
        persistence_alpha: f32,
    },
}

/// Bounded toolkit-independent 2D Vector Canvas specification.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VectorCanvasSpec {
    pub schema_version: u32,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background_color: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect_action_id: Option<String>,
    #[serde(default)]
    pub primitives: Vec<VectorCanvasPrimitive>,
}

fn validate_stroke(stroke: &VectorStrokeStyle, ctx: &str) -> Result<(), String> {
    if stroke.color.trim().is_empty() {
        return Err(format!("{ctx} stroke color must not be empty."));
    }
    if !stroke.width_px.is_finite() || stroke.width_px <= 0.0 || stroke.width_px > 64.0 {
        return Err(format!("{ctx} stroke width_px out of bounds."));
    }
    if stroke.dash_pattern_px.len() > 16
        || stroke
            .dash_pattern_px
            .iter()
            .any(|d| !d.is_finite() || *d <= 0.0)
    {
        return Err(format!("{ctx} dash_pattern_px invalid."));
    }
    if !stroke.glow_radius_px.is_finite()
        || stroke.glow_radius_px < 0.0
        || !stroke.glow_opacity.is_finite()
        || !(0.0..=1.0).contains(&stroke.glow_opacity)
    {
        return Err(format!("{ctx} glow settings invalid."));
    }
    Ok(())
}

fn validate_point(pt: [f32; 2], ctx: &str) -> Result<(), String> {
    if !pt[0].is_finite() || !pt[1].is_finite() {
        return Err(format!("{ctx} contains non-finite coordinate {:?}.", pt));
    }
    Ok(())
}

impl VectorCanvasSpec {
    /// Enforce schema version, primitive count, point count, and finite coordinate contracts.
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != VECTOR_CANVAS_SCHEMA_VERSION {
            return Err(format!(
                "Unsupported VectorCanvasSpec schema_version {}; expected {VECTOR_CANVAS_SCHEMA_VERSION}.",
                self.schema_version
            ));
        }
        if self.id.trim().is_empty() || self.id.len() > 128 {
            return Err("VectorCanvasSpec id must be non-empty and <= 128 bytes.".into());
        }
        if self.primitives.len() > MAX_VECTOR_CANVAS_PRIMITIVES {
            return Err(format!(
                "VectorCanvasSpec primitive count {} exceeds MAX_VECTOR_CANVAS_PRIMITIVES ({MAX_VECTOR_CANVAS_PRIMITIVES}).",
                self.primitives.len()
            ));
        }
        for (idx, prim) in self.primitives.iter().enumerate() {
            let ctx = format!("VectorCanvasSpec '{}' primitive[{idx}]", self.id);
            match prim {
                VectorCanvasPrimitive::DashedGrid { cols, rows, stroke } => {
                    if *cols == 0 || *rows == 0 || *cols > 256 || *rows > 256 {
                        return Err(format!("{ctx} grid dimensions out of range 1..=256."));
                    }
                    validate_stroke(stroke, &ctx)?;
                }
                VectorCanvasPrimitive::Polyline {
                    points_norm,
                    stroke,
                    ..
                } => {
                    if points_norm.len() < 2 || points_norm.len() > MAX_VECTOR_POINTS_PER_PRIMITIVE
                    {
                        return Err(format!(
                            "{ctx} polyline point count {} out of range 2..={MAX_VECTOR_POINTS_PER_PRIMITIVE}.",
                            points_norm.len()
                        ));
                    }
                    for &pt in points_norm {
                        validate_point(pt, &ctx)?;
                    }
                    validate_stroke(stroke, &ctx)?;
                }
                VectorCanvasPrimitive::CubicCurve {
                    p0,
                    c1,
                    c2,
                    p3,
                    subdivisions,
                    stroke,
                } => {
                    if *subdivisions == 0
                        || usize::from(*subdivisions) > MAX_VECTOR_POINTS_PER_PRIMITIVE
                    {
                        return Err(format!("{ctx} cubic curve subdivisions out of range."));
                    }
                    for &pt in [p0, c1, c2, p3] {
                        validate_point(pt, &ctx)?;
                    }
                    validate_stroke(stroke, &ctx)?;
                }
                VectorCanvasPrimitive::PhosphorTrace {
                    samples_norm,
                    core_color,
                    halo_color,
                    core_width_px,
                    halo_width_px,
                    persistence_alpha,
                } => {
                    if samples_norm.len() < 2
                        || samples_norm.len() > MAX_VECTOR_POINTS_PER_PRIMITIVE
                    {
                        return Err(format!(
                            "{ctx} phosphor samples count {} out of range.",
                            samples_norm.len()
                        ));
                    }
                    if core_color.trim().is_empty() || halo_color.trim().is_empty() {
                        return Err(format!("{ctx} phosphor colors must not be blank."));
                    }
                    if !core_width_px.is_finite()
                        || *core_width_px <= 0.0
                        || !halo_width_px.is_finite()
                        || *halo_width_px < *core_width_px
                        || !persistence_alpha.is_finite()
                        || !(0.0..=1.0).contains(persistence_alpha)
                    {
                        return Err(format!("{ctx} phosphor widths/alpha invalid."));
                    }
                    for &pt in samples_norm {
                        validate_point(pt, &ctx)?;
                    }
                }
            }
        }
        Ok(())
    }
}

/// Camera configuration for embedded `ui.viewport_3d` surfaces.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Viewport3dCameraSpec {
    pub eye: [f32; 3],
    pub target: [f32; 3],
    pub up: [f32; 3],
    pub fov_y_deg: f32,
    pub near_plane: f32,
    pub far_plane: f32,
}

impl Default for Viewport3dCameraSpec {
    fn default() -> Self {
        Self {
            eye: [0.0, 1.4, 3.2],
            target: [0.0, 0.0, 0.0],
            up: [0.0, 1.0, 0.0],
            fov_y_deg: 45.0,
            near_plane: 0.1,
            far_plane: 100.0,
        }
    }
}

/// Built-in geometric scene archetype rendered inside [`Viewport3dSpec`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Viewport3dScenePreset {
    #[default]
    StudioTurntable,
    WireframeGrid,
    BrassResonator,
    Custom,
}

/// Toolkit-independent embedded 3D viewport contract composable with `EffectActionPipeline`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Viewport3dSpec {
    pub schema_version: u32,
    pub id: String,
    #[serde(default)]
    pub camera: Viewport3dCameraSpec,
    #[serde(default)]
    pub preset: Viewport3dScenePreset,
    pub background_hex: String,
    pub accent_hex: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effect_action_id: Option<String>,
    #[serde(default)]
    pub turntable_angle_deg: f32,
}

impl Viewport3dSpec {
    /// Validate camera frustum bounds and finite transform parameters.
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != VECTOR_CANVAS_SCHEMA_VERSION {
            return Err(format!(
                "Unsupported Viewport3dSpec schema_version {}; expected {VECTOR_CANVAS_SCHEMA_VERSION}.",
                self.schema_version
            ));
        }
        if self.id.trim().is_empty() || self.id.len() > 128 {
            return Err("Viewport3dSpec id must be non-empty and <= 128 bytes.".into());
        }
        if !self.camera.eye.iter().all(|v| v.is_finite())
            || !self.camera.target.iter().all(|v| v.is_finite())
            || !self.camera.up.iter().all(|v| v.is_finite())
        {
            return Err("Viewport3dSpec camera vectors must be finite.".into());
        }
        if self.camera.eye == self.camera.target {
            return Err("Viewport3dSpec camera eye and target must differ.".into());
        }
        if !self.camera.fov_y_deg.is_finite()
            || !(5.0..=150.0).contains(&self.camera.fov_y_deg)
            || !self.camera.near_plane.is_finite()
            || self.camera.near_plane <= 0.0
            || !self.camera.far_plane.is_finite()
            || self.camera.far_plane <= self.camera.near_plane
        {
            return Err("Viewport3dSpec camera frustum is invalid.".into());
        }
        if !self.turntable_angle_deg.is_finite() {
            return Err("Viewport3dSpec turntable_angle_deg must be finite.".into());
        }
        if self.background_hex.trim().is_empty() || self.accent_hex.trim().is_empty() {
            return Err("Viewport3dSpec colors must not be blank.".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_and_round_trips_vector_canvas_and_viewport_3d() {
        let canvas = VectorCanvasSpec {
            schema_version: VECTOR_CANVAS_SCHEMA_VERSION,
            id: "eq-spectrum".into(),
            background_color: Some("#111318".into()),
            effect_action_id: Some("action.cuivre.obsidian_card".into()),
            primitives: vec![
                VectorCanvasPrimitive::DashedGrid {
                    cols: 8,
                    rows: 4,
                    stroke: VectorStrokeStyle {
                        color: "#3A4252".into(),
                        width_px: 1.0,
                        dash_pattern_px: vec![4.0, 4.0],
                        ..Default::default()
                    },
                },
                VectorCanvasPrimitive::CubicCurve {
                    p0: [0.05, 0.8],
                    c1: [0.35, 0.2],
                    c2: [0.65, 0.9],
                    p3: [0.95, 0.3],
                    subdivisions: 32,
                    stroke: VectorStrokeStyle::default(),
                },
                VectorCanvasPrimitive::PhosphorTrace {
                    samples_norm: vec![[0.0, 0.5], [0.5, 0.25], [1.0, 0.65]],
                    core_color: "#FFE2A8".into(),
                    halo_color: "#F59E28".into(),
                    core_width_px: 1.5,
                    halo_width_px: 5.0,
                    persistence_alpha: 0.75,
                },
            ],
        };
        canvas.validate().unwrap();
        let raw = serde_json::to_string(&canvas).unwrap();
        let decoded: VectorCanvasSpec = serde_json::from_str(&raw).unwrap();
        assert_eq!(canvas, decoded);

        let vp = Viewport3dSpec {
            schema_version: VECTOR_CANVAS_SCHEMA_VERSION,
            id: "resonator-3d".into(),
            camera: Viewport3dCameraSpec::default(),
            preset: Viewport3dScenePreset::BrassResonator,
            background_hex: "#101216".into(),
            accent_hex: "#F59E28".into(),
            effect_action_id: None,
            turntable_angle_deg: 28.0,
        };
        vp.validate().unwrap();
        let vp_raw = serde_json::to_string(&vp).unwrap();
        let vp_dec: Viewport3dSpec = serde_json::from_str(&vp_raw).unwrap();
        assert_eq!(vp, vp_dec);
    }
}
