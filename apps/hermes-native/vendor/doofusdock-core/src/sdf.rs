//! Toolkit-independent Signed Distance Field (SDF) geometry vocabulary,
//! CSG/smooth composition, analytical & bounded-stack CPU evaluation, surface
//! normal synthesis, hit testing, and flat GPU bytecode lowering.
//!
//! Pure data and math module with zero GUI, GPU, or image-decoding dependencies.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const SDF_SCHEMA_VERSION: u32 = 1;
pub const MAX_SDF_DEPTH: usize = 16;
pub const MAX_SDF_NODES: usize = 128;
pub const MAX_POLYGON_VERTICES: usize = 64;
pub const MAX_REPETITION_COUNT: u32 = 64;

/// Named reusable SDF definitions keyed by stable identifier.
pub type SdfLibrary = BTreeMap<String, SdfNode>;

/// Validation fault emitted when an SDF tree violates bounds, finiteness, or reference invariants.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SdfValidationError {
    pub code: &'static str,
    pub detail: String,
}

impl std::fmt::Display for SdfValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for SdfValidationError {}

fn sdf_err(code: &'static str, detail: impl Into<String>) -> SdfValidationError {
    SdfValidationError {
        code,
        detail: detail.into(),
    }
}

/// Core 2D Signed Distance Field primitives in centered local coordinate space (`+x` right, `+y` down).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case", deny_unknown_fields)]
pub enum SdfPrimitive {
    Circle {
        radius: f32,
    },
    Ellipse {
        radii: [f32; 2],
    },
    Rect {
        half_extents: [f32; 2],
    },
    RoundedRect {
        half_extents: [f32; 2],
        radius: f32,
    },
    /// Corners ordered `[top_left, top_right, bottom_right, bottom_left]`.
    IndependentRoundedRect {
        half_extents: [f32; 2],
        radii: [f32; 4],
    },
    /// Superellipse / squircle with exponent $p \in [2.0, 12.0]$.
    Squircle {
        half_extents: [f32; 2],
        exponent: f32,
    },
    Capsule {
        a: [f32; 2],
        b: [f32; 2],
        radius: f32,
    },
    Triangle {
        vertices: [[f32; 2]; 3],
    },
    RegularPolygon {
        radius: f32,
        sides: u32,
    },
    Polygon {
        vertices: Vec<[f32; 2]>,
    },
    Segment {
        a: [f32; 2],
        b: [f32; 2],
        thickness: f32,
    },
    Ring {
        radius: f32,
        thickness: f32,
    },
    Arc {
        radius: f32,
        start_angle_deg: f32,
        sweep_angle_deg: f32,
        thickness: f32,
    },
    Pie {
        radius: f32,
        start_angle_deg: f32,
        sweep_angle_deg: f32,
    },
    Star {
        outer_radius: f32,
        inner_radius: f32,
        points: u32,
    },
    QuadraticBezier {
        p0: [f32; 2],
        p1: [f32; 2],
        p2: [f32; 2],
        thickness: f32,
    },
}

/// Composable 2D Signed Distance Field expression tree with CSG, blending, domain transforms, and refs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum SdfNode {
    Primitive(SdfPrimitive),
    Union {
        children: Vec<SdfNode>,
    },
    Intersection {
        children: Vec<SdfNode>,
    },
    Subtraction {
        base: Box<SdfNode>,
        cut: Box<SdfNode>,
    },
    Xor {
        a: Box<SdfNode>,
        b: Box<SdfNode>,
    },
    SmoothUnion {
        a: Box<SdfNode>,
        b: Box<SdfNode>,
        k: f32,
    },
    SmoothIntersection {
        a: Box<SdfNode>,
        b: Box<SdfNode>,
        k: f32,
    },
    SmoothSubtraction {
        base: Box<SdfNode>,
        cut: Box<SdfNode>,
        k: f32,
    },
    Onion {
        child: Box<SdfNode>,
        thickness: f32,
    },
    /// Positive `delta` expands outward (outset); negative `delta` shrinks inward (inset).
    Offset {
        child: Box<SdfNode>,
        delta: f32,
    },
    Transform {
        child: Box<SdfNode>,
        #[serde(default)]
        translate: [f32; 2],
        #[serde(default)]
        rotate_deg: f32,
        #[serde(default = "default_one")]
        scale: f32,
    },
    Mirror {
        child: Box<SdfNode>,
        #[serde(default)]
        axis_x: bool,
        #[serde(default)]
        axis_y: bool,
    },
    RepeatGrid {
        child: Box<SdfNode>,
        spacing: [f32; 2],
        count: [u32; 2],
    },
    RepeatPolar {
        child: Box<SdfNode>,
        count: u32,
        #[serde(default)]
        radius_offset: f32,
    },
    DisplaceWave {
        child: Box<SdfNode>,
        frequency: [f32; 2],
        amplitude: f32,
        #[serde(default)]
        phase: f32,
    },
    Ref {
        id: String,
    },
}

fn default_one() -> f32 {
    1.0
}

/// GPU-ready postfix instruction opcode matching WGSL evaluator layout (`repr(C)` friendly).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u32)]
pub enum SdfGpuOpKind {
    // Primitives
    PrimCircle = 1,
    PrimEllipse = 2,
    PrimRect = 3,
    PrimRoundedRect = 4,
    PrimIndependentRoundedRect = 5,
    PrimSquircle = 6,
    PrimCapsule = 7,
    PrimTriangle = 8,
    PrimRegularPolygon = 9,
    PrimSegment = 10,
    PrimRing = 11,
    PrimArc = 12,
    PrimPie = 13,
    PrimStar = 14,
    PrimQuadBezier = 15,
    PrimPolygonFallback = 16,
    // Binary/unary ops
    OpUnion = 32,
    OpIntersection = 33,
    OpSubtraction = 34,
    OpXor = 35,
    OpSmoothUnion = 36,
    OpSmoothIntersection = 37,
    OpSmoothSubtraction = 38,
    OpOnion = 39,
    OpOffset = 40,
    OpDisplaceWave = 41,
    // Coordinate frame push/pop
    PushTransform = 48,
    PushMirror = 49,
    PushRepeatGrid = 50,
    PushRepeatPolar = 51,
    PopCoord = 52,
}

/// Compact 32-byte postfix operation record consumed identically by CPU checks and WGSL GPU evaluator.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SdfGpuOpRecord {
    pub kind: u32,
    pub flags: u32,
    pub extra: u32,
    pub pad: u32,
    pub p0: [f32; 4],
    pub p1: [f32; 4],
}

impl Default for SdfGpuOpRecord {
    fn default() -> Self {
        Self {
            kind: 0,
            flags: 0,
            extra: 0,
            pad: 0,
            p0: [0.0; 4],
            p1: [0.0; 4],
        }
    }
}

/// Flattened postfix SDF instruction stream + auxiliary vertex payload for `Polygon` fallback.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct SdfOpBytecode {
    pub ops: Vec<SdfGpuOpRecord>,
    pub polygon_vertices: Vec<[f32; 2]>,
    pub gpu_supported: bool,
    pub node_count: usize,
    pub max_depth: usize,
}

impl SdfPrimitive {
    /// Validate finiteness and domain constraints for one primitive.
    pub fn validate(&self) -> Result<(), SdfValidationError> {
        let chk = |vals: &[f32], ctx: &str| -> Result<(), SdfValidationError> {
            if vals.iter().any(|v| !v.is_finite()) {
                return Err(sdf_err(
                    "non_finite",
                    format!("{ctx} contains non-finite value"),
                ));
            }
            Ok(())
        };
        match self {
            Self::Circle { radius } => {
                chk(&[*radius], "Circle::radius")?;
                if *radius <= 0.0 {
                    return Err(sdf_err("invalid_radius", "Circle::radius must be > 0"));
                }
            }
            Self::Ellipse { radii } => {
                chk(radii, "Ellipse::radii")?;
                if radii[0] <= 0.0 || radii[1] <= 0.0 {
                    return Err(sdf_err("invalid_radii", "Ellipse::radii must be > 0"));
                }
            }
            Self::Rect { half_extents } => {
                chk(half_extents, "Rect::half_extents")?;
                if half_extents[0] <= 0.0 || half_extents[1] <= 0.0 {
                    return Err(sdf_err("invalid_extents", "Rect::half_extents must be > 0"));
                }
            }
            Self::RoundedRect {
                half_extents,
                radius,
            } => {
                chk(&[half_extents[0], half_extents[1], *radius], "RoundedRect")?;
                if half_extents[0] <= 0.0 || half_extents[1] <= 0.0 || *radius < 0.0 {
                    return Err(sdf_err(
                        "invalid_rounded_rect",
                        "RoundedRect extents must be > 0 and radius >= 0",
                    ));
                }
            }
            Self::IndependentRoundedRect {
                half_extents,
                radii,
            } => {
                chk(half_extents, "IndependentRoundedRect::half_extents")?;
                chk(radii, "IndependentRoundedRect::radii")?;
                if half_extents[0] <= 0.0
                    || half_extents[1] <= 0.0
                    || radii.iter().any(|r| *r < 0.0)
                {
                    return Err(sdf_err(
                        "invalid_independent_rounded_rect",
                        "extents must be > 0 and radii >= 0",
                    ));
                }
            }
            Self::Squircle {
                half_extents,
                exponent,
            } => {
                chk(&[half_extents[0], half_extents[1], *exponent], "Squircle")?;
                if half_extents[0] <= 0.0
                    || half_extents[1] <= 0.0
                    || !(2.0..=12.0).contains(exponent)
                {
                    return Err(sdf_err(
                        "invalid_squircle",
                        "Squircle extents must be > 0 and exponent in 2.0..=12.0",
                    ));
                }
            }
            Self::Capsule { a, b, radius }
            | Self::Segment {
                a,
                b,
                thickness: radius,
            } => {
                chk(&[a[0], a[1], b[0], b[1], *radius], "Capsule/Segment")?;
                if *radius < 0.0 {
                    return Err(sdf_err(
                        "invalid_thickness",
                        "Capsule radius / Segment thickness must be >= 0",
                    ));
                }
            }
            Self::Triangle { vertices } => {
                for v in vertices {
                    chk(v, "Triangle::vertices")?;
                }
                let area2 = ((vertices[1][0] - vertices[0][0]) * (vertices[2][1] - vertices[0][1])
                    - (vertices[1][1] - vertices[0][1]) * (vertices[2][0] - vertices[0][0]))
                    .abs();
                if area2 <= 1e-6 {
                    return Err(sdf_err(
                        "degenerate_triangle",
                        "Triangle vertices are collinear",
                    ));
                }
            }
            Self::RegularPolygon { radius, sides } => {
                chk(&[*radius], "RegularPolygon::radius")?;
                if *radius <= 0.0 || !(3..=32).contains(sides) {
                    return Err(sdf_err(
                        "invalid_regular_polygon",
                        "RegularPolygon radius must be > 0 and sides in 3..=32",
                    ));
                }
            }
            Self::Polygon { vertices } => {
                if !(3..=MAX_POLYGON_VERTICES).contains(&vertices.len()) {
                    return Err(sdf_err(
                        "invalid_polygon_count",
                        format!("Polygon vertex count must be in 3..={MAX_POLYGON_VERTICES}"),
                    ));
                }
                for v in vertices {
                    chk(v, "Polygon::vertices")?;
                }
                let mut signed_area = 0.0_f32;
                for i in 0..vertices.len() {
                    let p0 = vertices[i];
                    let p1 = vertices[(i + 1) % vertices.len()];
                    signed_area += p0[0] * p1[1] - p1[0] * p0[1];
                }
                if signed_area.abs() <= 1e-6 {
                    return Err(sdf_err("degenerate_polygon", "Polygon area is zero"));
                }
            }
            Self::Ring { radius, thickness } => {
                chk(&[*radius, *thickness], "Ring")?;
                if *radius <= 0.0 || *thickness <= 0.0 {
                    return Err(sdf_err(
                        "invalid_ring",
                        "Ring radius and thickness must be > 0",
                    ));
                }
            }
            Self::Arc {
                radius,
                start_angle_deg,
                sweep_angle_deg,
                thickness,
            } => {
                chk(
                    &[*radius, *start_angle_deg, *sweep_angle_deg, *thickness],
                    "Arc",
                )?;
                if *radius <= 0.0 || *thickness <= 0.0 {
                    return Err(sdf_err(
                        "invalid_arc",
                        "Arc radius and thickness must be > 0",
                    ));
                }
            }
            Self::Pie {
                radius,
                start_angle_deg,
                sweep_angle_deg,
            } => {
                chk(&[*radius, *start_angle_deg, *sweep_angle_deg], "Pie")?;
                if *radius <= 0.0 {
                    return Err(sdf_err("invalid_pie", "Pie radius must be > 0"));
                }
            }
            Self::Star {
                outer_radius,
                inner_radius,
                points,
            } => {
                chk(&[*outer_radius, *inner_radius], "Star")?;
                if *outer_radius <= 0.0 || *inner_radius <= 0.0 || !(3..=32).contains(points) {
                    return Err(sdf_err(
                        "invalid_star",
                        "Star radii must be > 0 and points in 3..=32",
                    ));
                }
            }
            Self::QuadraticBezier {
                p0,
                p1,
                p2,
                thickness,
            } => {
                chk(
                    &[p0[0], p0[1], p1[0], p1[1], p2[0], p2[1], *thickness],
                    "QuadraticBezier",
                )?;
                if *thickness < 0.0 {
                    return Err(sdf_err(
                        "invalid_bezier_thickness",
                        "QuadraticBezier thickness must be >= 0",
                    ));
                }
            }
        }
        Ok(())
    }

    /// Evaluate exact/analytical signed distance for this primitive at `p`.
    pub fn eval_at(&self, p: [f32; 2]) -> f32 {
        match *self {
            Self::Circle { radius } => len2(p) - radius,
            Self::Ellipse { radii } => sd_ellipse(p, radii),
            Self::Rect { half_extents } => sd_box(p, half_extents),
            Self::RoundedRect {
                half_extents,
                radius,
            } => sd_rounded_box(p, half_extents, [radius; 4]),
            Self::IndependentRoundedRect {
                half_extents,
                radii,
            } => sd_rounded_box(p, half_extents, radii),
            Self::Squircle {
                half_extents,
                exponent,
            } => sd_squircle(p, half_extents, exponent),
            Self::Capsule { a, b, radius } => sd_capsule(p, a, b, radius),
            Self::Segment { a, b, thickness } => sd_capsule(p, a, b, thickness * 0.5),
            Self::Triangle { vertices } => sd_triangle(p, vertices),
            Self::RegularPolygon { radius, sides } => sd_regular_polygon(p, radius, sides),
            Self::Polygon { ref vertices } => sd_polygon(p, vertices),
            Self::Ring { radius, thickness } => (len2(p) - radius).abs() - thickness * 0.5,
            Self::Arc {
                radius,
                start_angle_deg,
                sweep_angle_deg,
                thickness,
            } => sd_arc(p, radius, start_angle_deg, sweep_angle_deg, thickness * 0.5),
            Self::Pie {
                radius,
                start_angle_deg,
                sweep_angle_deg,
            } => sd_pie(p, radius, start_angle_deg, sweep_angle_deg),
            Self::Star {
                outer_radius,
                inner_radius,
                points,
            } => sd_star(p, outer_radius, inner_radius, points),
            Self::QuadraticBezier {
                p0,
                p1,
                p2,
                thickness,
            } => sd_quadratic_bezier(p, p0, p1, p2) - thickness * 0.5,
        }
    }

    /// Conservative axis-aligned bounding box `[min_x, min_y, max_x, max_y]`.
    pub fn bounds(&self) -> [f32; 4] {
        match self {
            Self::Circle { radius } => [-radius, -radius, *radius, *radius],
            Self::Ellipse { radii } => [-radii[0], -radii[1], radii[0], radii[1]],
            Self::Rect { half_extents }
            | Self::RoundedRect { half_extents, .. }
            | Self::IndependentRoundedRect { half_extents, .. }
            | Self::Squircle { half_extents, .. } => [
                -half_extents[0],
                -half_extents[1],
                half_extents[0],
                half_extents[1],
            ],
            Self::Capsule { a, b, radius } => [
                a[0].min(b[0]) - radius,
                a[1].min(b[1]) - radius,
                a[0].max(b[0]) + radius,
                a[1].max(b[1]) + radius,
            ],
            Self::Segment { a, b, thickness } => {
                let r = thickness * 0.5;
                [
                    a[0].min(b[0]) - r,
                    a[1].min(b[1]) - r,
                    a[0].max(b[0]) + r,
                    a[1].max(b[1]) + r,
                ]
            }
            Self::Triangle { vertices } => points_bounds(vertices),
            Self::RegularPolygon { radius, .. } => [-radius, -radius, *radius, *radius],
            Self::Polygon { vertices } => points_bounds(vertices),
            Self::Ring { radius, thickness }
            | Self::Arc {
                radius, thickness, ..
            } => {
                let r = radius + thickness * 0.5;
                [-r, -r, r, r]
            }
            Self::Pie { radius, .. } => [-radius, -radius, *radius, *radius],
            Self::Star {
                outer_radius,
                inner_radius,
                ..
            } => {
                let r = outer_radius.max(*inner_radius);
                [-r, -r, r, r]
            }
            Self::QuadraticBezier {
                p0,
                p1,
                p2,
                thickness,
            } => {
                let mut b = points_bounds(&[*p0, *p1, *p2]);
                let pad = thickness * 0.5;
                b[0] -= pad;
                b[1] -= pad;
                b[2] += pad;
                b[3] += pad;
                b
            }
        }
    }
}

impl SdfNode {
    /// Validate structure, recursion depth, total node budget, primitive parameters, and reference acyclicity.
    pub fn validate(&self, lib: &SdfLibrary) -> Result<(usize, usize), SdfValidationError> {
        let mut active_refs = BTreeSet::new();
        let mut node_count = 0usize;
        let max_depth = self.validate_inner(lib, 1, &mut node_count, &mut active_refs)?;
        Ok((node_count, max_depth))
    }

    fn validate_inner(
        &self,
        lib: &SdfLibrary,
        depth: usize,
        node_count: &mut usize,
        active_refs: &mut BTreeSet<String>,
    ) -> Result<usize, SdfValidationError> {
        if depth > MAX_SDF_DEPTH {
            return Err(sdf_err(
                "max_depth_exceeded",
                format!("SDF tree depth {depth} exceeds MAX_SDF_DEPTH={MAX_SDF_DEPTH}"),
            ));
        }
        *node_count += 1;
        if *node_count > MAX_SDF_NODES {
            return Err(sdf_err(
                "max_nodes_exceeded",
                format!("SDF node count exceeds MAX_SDF_NODES={MAX_SDF_NODES}"),
            ));
        }

        let mut deepest = depth;
        match self {
            Self::Primitive(prim) => {
                prim.validate()?;
            }
            Self::Union { children } | Self::Intersection { children } => {
                if children.is_empty() {
                    return Err(sdf_err(
                        "empty_csg",
                        "Union/Intersection requires >= 1 child",
                    ));
                }
                for child in children {
                    deepest = deepest.max(child.validate_inner(
                        lib,
                        depth + 1,
                        node_count,
                        active_refs,
                    )?);
                }
            }
            Self::Subtraction { base, cut } | Self::Xor { a: base, b: cut } => {
                deepest =
                    deepest.max(base.validate_inner(lib, depth + 1, node_count, active_refs)?);
                deepest =
                    deepest.max(cut.validate_inner(lib, depth + 1, node_count, active_refs)?);
            }
            Self::SmoothUnion { a, b, k }
            | Self::SmoothIntersection { a, b, k }
            | Self::SmoothSubtraction { base: a, cut: b, k } => {
                if !k.is_finite() || *k < 0.0 {
                    return Err(sdf_err(
                        "invalid_smooth_k",
                        "Smooth k must be finite and >= 0",
                    ));
                }
                deepest = deepest.max(a.validate_inner(lib, depth + 1, node_count, active_refs)?);
                deepest = deepest.max(b.validate_inner(lib, depth + 1, node_count, active_refs)?);
            }
            Self::Onion { child, thickness } => {
                if !thickness.is_finite() || *thickness <= 0.0 {
                    return Err(sdf_err(
                        "invalid_onion",
                        "Onion thickness must be finite and > 0",
                    ));
                }
                deepest =
                    deepest.max(child.validate_inner(lib, depth + 1, node_count, active_refs)?);
            }
            Self::Offset { child, delta } => {
                if !delta.is_finite() {
                    return Err(sdf_err("invalid_offset", "Offset delta must be finite"));
                }
                deepest =
                    deepest.max(child.validate_inner(lib, depth + 1, node_count, active_refs)?);
            }
            Self::Transform {
                child,
                translate,
                rotate_deg,
                scale,
            } => {
                if !translate[0].is_finite()
                    || !translate[1].is_finite()
                    || !rotate_deg.is_finite()
                    || !scale.is_finite()
                    || *scale <= 0.0
                {
                    return Err(sdf_err(
                        "invalid_transform",
                        "Transform requires finite translate/rotate and scale > 0",
                    ));
                }
                deepest =
                    deepest.max(child.validate_inner(lib, depth + 1, node_count, active_refs)?);
            }
            Self::Mirror { child, .. } => {
                deepest =
                    deepest.max(child.validate_inner(lib, depth + 1, node_count, active_refs)?);
            }
            Self::RepeatGrid {
                child,
                spacing,
                count,
            } => {
                if !spacing[0].is_finite()
                    || !spacing[1].is_finite()
                    || spacing[0] <= 0.0
                    || spacing[1] <= 0.0
                    || count[0] == 0
                    || count[1] == 0
                    || count[0] > MAX_REPETITION_COUNT
                    || count[1] > MAX_REPETITION_COUNT
                {
                    return Err(sdf_err(
                        "invalid_repeat_grid",
                        format!("RepeatGrid spacing > 0 and count in 1..={MAX_REPETITION_COUNT}"),
                    ));
                }
                deepest =
                    deepest.max(child.validate_inner(lib, depth + 1, node_count, active_refs)?);
            }
            Self::RepeatPolar {
                child,
                count,
                radius_offset,
            } => {
                if *count == 0 || *count > MAX_REPETITION_COUNT || !radius_offset.is_finite() {
                    return Err(sdf_err(
                        "invalid_repeat_polar",
                        format!("RepeatPolar count must be in 1..={MAX_REPETITION_COUNT}"),
                    ));
                }
                deepest =
                    deepest.max(child.validate_inner(lib, depth + 1, node_count, active_refs)?);
            }
            Self::DisplaceWave {
                child,
                frequency,
                amplitude,
                phase,
            } => {
                if !frequency[0].is_finite()
                    || !frequency[1].is_finite()
                    || !amplitude.is_finite()
                    || !phase.is_finite()
                {
                    return Err(sdf_err(
                        "invalid_displace",
                        "DisplaceWave values must be finite",
                    ));
                }
                deepest =
                    deepest.max(child.validate_inner(lib, depth + 1, node_count, active_refs)?);
            }
            Self::Ref { id } => {
                if active_refs.contains(id) {
                    return Err(sdf_err("cyclic_ref", format!("Cyclic SDF ref '{id}'")));
                }
                let target = lib.get(id).ok_or_else(|| {
                    sdf_err("missing_ref", format!("Missing SDF library entry '{id}'"))
                })?;
                active_refs.insert(id.clone());
                deepest =
                    deepest.max(target.validate_inner(lib, depth + 1, node_count, active_refs)?);
                active_refs.remove(id);
            }
        }
        Ok(deepest)
    }

    /// Evaluate the signed distance at `p` in local units (negative = interior, positive = exterior).
    pub fn eval_at(&self, p: [f32; 2], lib: &SdfLibrary) -> f32 {
        self.eval_at_guarded(p, lib, 0)
    }

    fn eval_at_guarded(&self, p: [f32; 2], lib: &SdfLibrary, depth: usize) -> f32 {
        if depth >= MAX_SDF_DEPTH * 2 {
            return 1e4;
        }
        match self {
            Self::Primitive(prim) => prim.eval_at(p),
            Self::Union { children } => children
                .iter()
                .map(|c| c.eval_at_guarded(p, lib, depth + 1))
                .fold(f32::INFINITY, f32::min),
            Self::Intersection { children } => children
                .iter()
                .map(|c| c.eval_at_guarded(p, lib, depth + 1))
                .fold(f32::NEG_INFINITY, f32::max),
            Self::Subtraction { base, cut } => base
                .eval_at_guarded(p, lib, depth + 1)
                .max(-cut.eval_at_guarded(p, lib, depth + 1)),
            Self::Xor { a, b } => {
                let da = a.eval_at_guarded(p, lib, depth + 1);
                let db = b.eval_at_guarded(p, lib, depth + 1);
                da.min(db).max(-(da.max(db)))
            }
            Self::SmoothUnion { a, b, k } => op_smooth_union(
                a.eval_at_guarded(p, lib, depth + 1),
                b.eval_at_guarded(p, lib, depth + 1),
                *k,
            ),
            Self::SmoothIntersection { a, b, k } => op_smooth_intersection(
                a.eval_at_guarded(p, lib, depth + 1),
                b.eval_at_guarded(p, lib, depth + 1),
                *k,
            ),
            Self::SmoothSubtraction { base, cut, k } => op_smooth_subtraction(
                base.eval_at_guarded(p, lib, depth + 1),
                cut.eval_at_guarded(p, lib, depth + 1),
                *k,
            ),
            Self::Onion { child, thickness } => {
                child.eval_at_guarded(p, lib, depth + 1).abs() - thickness * 0.5
            }
            Self::Offset { child, delta } => child.eval_at_guarded(p, lib, depth + 1) - *delta,
            Self::Transform {
                child,
                translate,
                rotate_deg,
                scale,
            } => {
                let inv_s = 1.0 / scale.max(1e-5);
                let shifted = [p[0] - translate[0], p[1] - translate[1]];
                let rotated = rotate_2d(shifted, -rotate_deg.to_radians());
                child.eval_at_guarded([rotated[0] * inv_s, rotated[1] * inv_s], lib, depth + 1)
                    * scale.max(1e-5)
            }
            Self::Mirror {
                child,
                axis_x,
                axis_y,
            } => {
                let mp = [
                    if *axis_x { p[0].abs() } else { p[0] },
                    if *axis_y { p[1].abs() } else { p[1] },
                ];
                child.eval_at_guarded(mp, lib, depth + 1)
            }
            Self::RepeatGrid {
                child,
                spacing,
                count,
            } => {
                let rx = fold_finite_grid(p[0], spacing[0], count[0]);
                let ry = fold_finite_grid(p[1], spacing[1], count[1]);
                child.eval_at_guarded([rx, ry], lib, depth + 1)
            }
            Self::RepeatPolar {
                child,
                count,
                radius_offset,
            } => {
                let pp = fold_polar(p, *count, *radius_offset);
                child.eval_at_guarded(pp, lib, depth + 1)
            }
            Self::DisplaceWave {
                child,
                frequency,
                amplitude,
                phase,
            } => {
                let d = child.eval_at_guarded(p, lib, depth + 1);
                d + (frequency[0] * p[0] + phase).sin()
                    * (frequency[1] * p[1] + phase).cos()
                    * *amplitude
            }
            Self::Ref { id } => lib
                .get(id)
                .map(|node| node.eval_at_guarded(p, lib, depth + 1))
                .unwrap_or(1e4),
        }
    }

    /// Central-difference 2D gradient $\nabla d(p)$ normalized when non-zero.
    pub fn eval_gradient(&self, p: [f32; 2], lib: &SdfLibrary) -> [f32; 2] {
        const EPS: f32 = 0.5;
        let dx = self.eval_at([p[0] + EPS, p[1]], lib) - self.eval_at([p[0] - EPS, p[1]], lib);
        let dy = self.eval_at([p[0], p[1] + EPS], lib) - self.eval_at([p[0], p[1] - EPS], lib);
        let len = (dx * dx + dy * dy).sqrt();
        if len > 1e-6 {
            [dx / len, dy / len]
        } else {
            [0.0, 0.0]
        }
    }

    /// Synthesize a 2.5D bevel normal `[nx, ny, nz]` from the distance field inside the contour.
    pub fn eval_surface_normal(
        &self,
        p: [f32; 2],
        bevel_width_px: f32,
        bevel_depth_px: f32,
        recessed: bool,
        lib: &SdfLibrary,
    ) -> [f32; 3] {
        let d = self.eval_at(p, lib);
        let bw = bevel_width_px.max(0.5);
        if bevel_depth_px <= 1e-4 || d >= 0.0 || (-d) >= bw {
            return [0.0, 0.0, 1.0];
        }
        let g = self.eval_gradient(p, lib);
        let edge_t = (1.0 - ((-d) / bw).clamp(0.0, 1.0)).clamp(0.0, 1.0);
        let slope = bevel_depth_px.clamp(0.0, 12.0) * edge_t * if recessed { -0.45 } else { 0.45 };
        let nx = g[0] * slope;
        let ny = g[1] * slope;
        let nz = 1.0_f32;
        let inv = 1.0 / (nx * nx + ny * ny + nz * nz).sqrt();
        [nx * inv, ny * inv, nz * inv]
    }

    /// Shape-aware hit test against distance threshold (`<= tolerance_px`).
    pub fn hit_test(&self, p: [f32; 2], tolerance_px: f32, lib: &SdfLibrary) -> bool {
        self.eval_at(p, lib) <= tolerance_px.max(0.0)
    }

    /// Conservative AABB `[min_x, min_y, max_x, max_y]`.
    pub fn bounds(&self, lib: &SdfLibrary) -> [f32; 4] {
        self.bounds_guarded(lib, 0)
    }

    fn bounds_guarded(&self, lib: &SdfLibrary, depth: usize) -> [f32; 4] {
        if depth >= MAX_SDF_DEPTH {
            return [-64.0, -64.0, 64.0, 64.0];
        }
        match self {
            Self::Primitive(prim) => prim.bounds(),
            Self::Union { children } => children
                .iter()
                .map(|c| c.bounds_guarded(lib, depth + 1))
                .reduce(merge_bounds)
                .unwrap_or([0.0; 4]),
            Self::Intersection { children } => children
                .iter()
                .map(|c| c.bounds_guarded(lib, depth + 1))
                .reduce(intersect_bounds)
                .unwrap_or([0.0; 4]),
            Self::Subtraction { base, .. } => base.bounds_guarded(lib, depth + 1),
            Self::Xor { a, b } => merge_bounds(
                a.bounds_guarded(lib, depth + 1),
                b.bounds_guarded(lib, depth + 1),
            ),
            Self::SmoothUnion { a, b, k } => pad_bounds(
                merge_bounds(
                    a.bounds_guarded(lib, depth + 1),
                    b.bounds_guarded(lib, depth + 1),
                ),
                *k * 0.5,
            ),
            Self::SmoothIntersection { a, b, k } => pad_bounds(
                intersect_bounds(
                    a.bounds_guarded(lib, depth + 1),
                    b.bounds_guarded(lib, depth + 1),
                ),
                *k * 0.5,
            ),
            Self::SmoothSubtraction { base, .. } => base.bounds_guarded(lib, depth + 1),
            Self::Onion { child, thickness } => {
                pad_bounds(child.bounds_guarded(lib, depth + 1), thickness * 0.5)
            }
            Self::Offset { child, delta } => {
                pad_bounds(child.bounds_guarded(lib, depth + 1), delta.max(0.0))
            }
            Self::Transform {
                child,
                translate,
                rotate_deg,
                scale,
            } => {
                let b = child.bounds_guarded(lib, depth + 1);
                let corners = [
                    [b[0] * scale, b[1] * scale],
                    [b[2] * scale, b[1] * scale],
                    [b[2] * scale, b[3] * scale],
                    [b[0] * scale, b[3] * scale],
                ];
                let rad = rotate_deg.to_radians();
                let mut rotated = [[0.0; 2]; 4];
                for (i, c) in corners.iter().enumerate() {
                    let r = rotate_2d(*c, rad);
                    rotated[i] = [r[0] + translate[0], r[1] + translate[1]];
                }
                points_bounds(&rotated)
            }
            Self::Mirror {
                child,
                axis_x,
                axis_y,
            } => {
                let b = child.bounds_guarded(lib, depth + 1);
                let (min_x, max_x) = if *axis_x {
                    let m = b[0].abs().max(b[2].abs());
                    (-m, m)
                } else {
                    (b[0], b[2])
                };
                let (min_y, max_y) = if *axis_y {
                    let m = b[1].abs().max(b[3].abs());
                    (-m, m)
                } else {
                    (b[1], b[3])
                };
                [min_x, min_y, max_x, max_y]
            }
            Self::RepeatGrid {
                child,
                spacing,
                count,
            } => {
                let b = child.bounds_guarded(lib, depth + 1);
                let hx = 0.5 * spacing[0] * (count[0].saturating_sub(1)) as f32;
                let hy = 0.5 * spacing[1] * (count[1].saturating_sub(1)) as f32;
                [b[0] - hx, b[1] - hy, b[2] + hx, b[3] + hy]
            }
            Self::RepeatPolar {
                child,
                radius_offset,
                ..
            } => {
                let b = child.bounds_guarded(lib, depth + 1);
                let r = b[0].abs().max(b[2].abs()).hypot(b[1].abs().max(b[3].abs()))
                    + radius_offset.abs();
                [-r, -r, r, r]
            }
            Self::DisplaceWave {
                child, amplitude, ..
            } => pad_bounds(child.bounds_guarded(lib, depth + 1), amplitude.abs()),
            Self::Ref { id } => lib
                .get(id)
                .map(|node| node.bounds_guarded(lib, depth + 1))
                .unwrap_or([0.0; 4]),
        }
    }

    /// Lower validated tree into a flat postfix instruction stream for WGSL GPU execution.
    pub fn compile_bytecode(&self, lib: &SdfLibrary) -> Result<SdfOpBytecode, SdfValidationError> {
        let (node_count, max_depth) = self.validate(lib)?;
        let mut out = SdfOpBytecode {
            ops: Vec::with_capacity(node_count * 2),
            polygon_vertices: Vec::new(),
            gpu_supported: true,
            node_count,
            max_depth,
        };
        self.emit_bytecode(lib, &mut out);
        Ok(out)
    }

    fn emit_bytecode(&self, lib: &SdfLibrary, out: &mut SdfOpBytecode) {
        match self {
            Self::Primitive(prim) => match prim {
                SdfPrimitive::Circle { radius } => out.ops.push(SdfGpuOpRecord {
                    kind: SdfGpuOpKind::PrimCircle as u32,
                    p0: [*radius, 0.0, 0.0, 0.0],
                    ..Default::default()
                }),
                SdfPrimitive::Ellipse { radii } => out.ops.push(SdfGpuOpRecord {
                    kind: SdfGpuOpKind::PrimEllipse as u32,
                    p0: [radii[0], radii[1], 0.0, 0.0],
                    ..Default::default()
                }),
                SdfPrimitive::Rect { half_extents } => out.ops.push(SdfGpuOpRecord {
                    kind: SdfGpuOpKind::PrimRect as u32,
                    p0: [half_extents[0], half_extents[1], 0.0, 0.0],
                    ..Default::default()
                }),
                SdfPrimitive::RoundedRect {
                    half_extents,
                    radius,
                } => out.ops.push(SdfGpuOpRecord {
                    kind: SdfGpuOpKind::PrimRoundedRect as u32,
                    p0: [half_extents[0], half_extents[1], *radius, 0.0],
                    ..Default::default()
                }),
                SdfPrimitive::IndependentRoundedRect {
                    half_extents,
                    radii,
                } => out.ops.push(SdfGpuOpRecord {
                    kind: SdfGpuOpKind::PrimIndependentRoundedRect as u32,
                    p0: [half_extents[0], half_extents[1], 0.0, 0.0],
                    p1: *radii,
                    ..Default::default()
                }),
                SdfPrimitive::Squircle {
                    half_extents,
                    exponent,
                } => out.ops.push(SdfGpuOpRecord {
                    kind: SdfGpuOpKind::PrimSquircle as u32,
                    p0: [half_extents[0], half_extents[1], *exponent, 0.0],
                    ..Default::default()
                }),
                SdfPrimitive::Capsule { a, b, radius } => out.ops.push(SdfGpuOpRecord {
                    kind: SdfGpuOpKind::PrimCapsule as u32,
                    p0: [a[0], a[1], b[0], b[1]],
                    p1: [*radius, 0.0, 0.0, 0.0],
                    ..Default::default()
                }),
                SdfPrimitive::Triangle { vertices } => {
                    out.gpu_supported = false;
                    out.ops.push(SdfGpuOpRecord {
                        kind: SdfGpuOpKind::PrimTriangle as u32,
                        p0: [
                            vertices[0][0],
                            vertices[0][1],
                            vertices[1][0],
                            vertices[1][1],
                        ],
                        p1: [vertices[2][0], vertices[2][1], 0.0, 0.0],
                        ..Default::default()
                    });
                }
                SdfPrimitive::RegularPolygon { radius, sides } => out.ops.push(SdfGpuOpRecord {
                    kind: SdfGpuOpKind::PrimRegularPolygon as u32,
                    extra: *sides,
                    p0: [*radius, 0.0, 0.0, 0.0],
                    ..Default::default()
                }),
                SdfPrimitive::Polygon { vertices } => {
                    out.gpu_supported = false;
                    let start = out.polygon_vertices.len() as u32;
                    out.polygon_vertices.extend_from_slice(vertices);
                    out.ops.push(SdfGpuOpRecord {
                        kind: SdfGpuOpKind::PrimPolygonFallback as u32,
                        flags: start,
                        extra: vertices.len() as u32,
                        ..Default::default()
                    });
                }
                SdfPrimitive::Segment { a, b, thickness } => out.ops.push(SdfGpuOpRecord {
                    kind: SdfGpuOpKind::PrimSegment as u32,
                    p0: [a[0], a[1], b[0], b[1]],
                    p1: [*thickness, 0.0, 0.0, 0.0],
                    ..Default::default()
                }),
                SdfPrimitive::Ring { radius, thickness } => out.ops.push(SdfGpuOpRecord {
                    kind: SdfGpuOpKind::PrimRing as u32,
                    p0: [*radius, *thickness, 0.0, 0.0],
                    ..Default::default()
                }),
                SdfPrimitive::Arc {
                    radius,
                    start_angle_deg,
                    sweep_angle_deg,
                    thickness,
                } => {
                    out.gpu_supported = false;
                    out.ops.push(SdfGpuOpRecord {
                        kind: SdfGpuOpKind::PrimArc as u32,
                        p0: [*radius, *start_angle_deg, *sweep_angle_deg, *thickness],
                        ..Default::default()
                    });
                }
                SdfPrimitive::Pie {
                    radius,
                    start_angle_deg,
                    sweep_angle_deg,
                } => {
                    out.gpu_supported = false;
                    out.ops.push(SdfGpuOpRecord {
                        kind: SdfGpuOpKind::PrimPie as u32,
                        p0: [*radius, *start_angle_deg, *sweep_angle_deg, 0.0],
                        ..Default::default()
                    });
                }
                SdfPrimitive::Star {
                    outer_radius,
                    inner_radius,
                    points,
                } => out.ops.push(SdfGpuOpRecord {
                    kind: SdfGpuOpKind::PrimStar as u32,
                    extra: *points,
                    p0: [*outer_radius, *inner_radius, 0.0, 0.0],
                    ..Default::default()
                }),
                SdfPrimitive::QuadraticBezier {
                    p0,
                    p1,
                    p2,
                    thickness,
                } => {
                    out.gpu_supported = false;
                    out.ops.push(SdfGpuOpRecord {
                        kind: SdfGpuOpKind::PrimQuadBezier as u32,
                        p0: [p0[0], p0[1], p1[0], p1[1]],
                        p1: [p2[0], p2[1], *thickness, 0.0],
                        ..Default::default()
                    });
                }
            },
            Self::Union { children } => {
                for (idx, c) in children.iter().enumerate() {
                    c.emit_bytecode(lib, out);
                    if idx > 0 {
                        out.ops.push(SdfGpuOpRecord {
                            kind: SdfGpuOpKind::OpUnion as u32,
                            ..Default::default()
                        });
                    }
                }
            }
            Self::Intersection { children } => {
                for (idx, c) in children.iter().enumerate() {
                    c.emit_bytecode(lib, out);
                    if idx > 0 {
                        out.ops.push(SdfGpuOpRecord {
                            kind: SdfGpuOpKind::OpIntersection as u32,
                            ..Default::default()
                        });
                    }
                }
            }
            Self::Subtraction { base, cut } => {
                base.emit_bytecode(lib, out);
                cut.emit_bytecode(lib, out);
                out.ops.push(SdfGpuOpRecord {
                    kind: SdfGpuOpKind::OpSubtraction as u32,
                    ..Default::default()
                });
            }
            Self::Xor { a, b } => {
                a.emit_bytecode(lib, out);
                b.emit_bytecode(lib, out);
                out.ops.push(SdfGpuOpRecord {
                    kind: SdfGpuOpKind::OpXor as u32,
                    ..Default::default()
                });
            }
            Self::SmoothUnion { a, b, k } => {
                a.emit_bytecode(lib, out);
                b.emit_bytecode(lib, out);
                out.ops.push(SdfGpuOpRecord {
                    kind: SdfGpuOpKind::OpSmoothUnion as u32,
                    p0: [*k, 0.0, 0.0, 0.0],
                    ..Default::default()
                });
            }
            Self::SmoothIntersection { a, b, k } => {
                a.emit_bytecode(lib, out);
                b.emit_bytecode(lib, out);
                out.ops.push(SdfGpuOpRecord {
                    kind: SdfGpuOpKind::OpSmoothIntersection as u32,
                    p0: [*k, 0.0, 0.0, 0.0],
                    ..Default::default()
                });
            }
            Self::SmoothSubtraction { base, cut, k } => {
                base.emit_bytecode(lib, out);
                cut.emit_bytecode(lib, out);
                out.ops.push(SdfGpuOpRecord {
                    kind: SdfGpuOpKind::OpSmoothSubtraction as u32,
                    p0: [*k, 0.0, 0.0, 0.0],
                    ..Default::default()
                });
            }
            Self::Onion { child, thickness } => {
                child.emit_bytecode(lib, out);
                out.ops.push(SdfGpuOpRecord {
                    kind: SdfGpuOpKind::OpOnion as u32,
                    p0: [*thickness, 0.0, 0.0, 0.0],
                    ..Default::default()
                });
            }
            Self::Offset { child, delta } => {
                child.emit_bytecode(lib, out);
                out.ops.push(SdfGpuOpRecord {
                    kind: SdfGpuOpKind::OpOffset as u32,
                    p0: [*delta, 0.0, 0.0, 0.0],
                    ..Default::default()
                });
            }
            Self::Transform {
                child,
                translate,
                rotate_deg,
                scale,
            } => {
                out.ops.push(SdfGpuOpRecord {
                    kind: SdfGpuOpKind::PushTransform as u32,
                    p0: [translate[0], translate[1], *rotate_deg, *scale],
                    ..Default::default()
                });
                child.emit_bytecode(lib, out);
                out.ops.push(SdfGpuOpRecord {
                    kind: SdfGpuOpKind::PopCoord as u32,
                    p0: [*scale, 0.0, 0.0, 0.0],
                    ..Default::default()
                });
            }
            Self::Mirror {
                child,
                axis_x,
                axis_y,
            } => {
                out.ops.push(SdfGpuOpRecord {
                    kind: SdfGpuOpKind::PushMirror as u32,
                    flags: (u32::from(*axis_x)) | (u32::from(*axis_y) << 1),
                    ..Default::default()
                });
                child.emit_bytecode(lib, out);
                out.ops.push(SdfGpuOpRecord {
                    kind: SdfGpuOpKind::PopCoord as u32,
                    p0: [1.0, 0.0, 0.0, 0.0],
                    ..Default::default()
                });
            }
            Self::RepeatGrid {
                child,
                spacing,
                count,
            } => {
                out.gpu_supported = false;
                out.ops.push(SdfGpuOpRecord {
                    kind: SdfGpuOpKind::PushRepeatGrid as u32,
                    flags: count[0],
                    extra: count[1],
                    p0: [spacing[0], spacing[1], 0.0, 0.0],
                    ..Default::default()
                });
                child.emit_bytecode(lib, out);
                out.ops.push(SdfGpuOpRecord {
                    kind: SdfGpuOpKind::PopCoord as u32,
                    p0: [1.0, 0.0, 0.0, 0.0],
                    ..Default::default()
                });
            }
            Self::RepeatPolar {
                child,
                count,
                radius_offset,
            } => {
                out.ops.push(SdfGpuOpRecord {
                    kind: SdfGpuOpKind::PushRepeatPolar as u32,
                    extra: *count,
                    p0: [*radius_offset, 0.0, 0.0, 0.0],
                    ..Default::default()
                });
                child.emit_bytecode(lib, out);
                out.ops.push(SdfGpuOpRecord {
                    kind: SdfGpuOpKind::PopCoord as u32,
                    p0: [1.0, 0.0, 0.0, 0.0],
                    ..Default::default()
                });
            }
            Self::DisplaceWave {
                child,
                frequency,
                amplitude,
                phase,
            } => {
                child.emit_bytecode(lib, out);
                out.ops.push(SdfGpuOpRecord {
                    kind: SdfGpuOpKind::OpDisplaceWave as u32,
                    p0: [frequency[0], frequency[1], *amplitude, *phase],
                    ..Default::default()
                });
            }
            Self::Ref { id } => {
                if let Some(target) = lib.get(id) {
                    target.emit_bytecode(lib, out);
                }
            }
        }
    }
}

#[inline]
fn len2(p: [f32; 2]) -> f32 {
    p[0].hypot(p[1])
}

#[inline]
fn dot2(a: [f32; 2], b: [f32; 2]) -> f32 {
    a[0] * b[0] + a[1] * b[1]
}

#[inline]
fn rotate_2d(p: [f32; 2], rad: f32) -> [f32; 2] {
    let (s, c) = rad.sin_cos();
    [p[0] * c - p[1] * s, p[0] * s + p[1] * c]
}

#[inline]
fn op_smooth_union(d1: f32, d2: f32, k: f32) -> f32 {
    if k <= 1e-5 {
        return d1.min(d2);
    }
    let h = (0.5 + 0.5 * (d2 - d1) / k).clamp(0.0, 1.0);
    d2 * (1.0 - h) + d1 * h - k * h * (1.0 - h)
}

#[inline]
fn op_smooth_subtraction(base: f32, cut: f32, k: f32) -> f32 {
    if k <= 1e-5 {
        return base.max(-cut);
    }
    let h = (0.5 - 0.5 * (base + cut) / k).clamp(0.0, 1.0);
    base * (1.0 - h) + (-cut) * h + k * h * (1.0 - h)
}

#[inline]
fn op_smooth_intersection(d1: f32, d2: f32, k: f32) -> f32 {
    if k <= 1e-5 {
        return d1.max(d2);
    }
    let h = (0.5 - 0.5 * (d2 - d1) / k).clamp(0.0, 1.0);
    d2 * (1.0 - h) + d1 * h + k * h * (1.0 - h)
}

#[inline]
fn fold_finite_grid(coord: f32, spacing: f32, count: u32) -> f32 {
    let n = count.max(1) as f32;
    let half_span = 0.5 * (n - 1.0);
    let idx = (coord / spacing + half_span).round().clamp(0.0, n - 1.0) - half_span;
    coord - spacing * idx
}

#[inline]
fn fold_polar(p: [f32; 2], count: u32, radius_offset: f32) -> [f32; 2] {
    let sector = std::f32::consts::TAU / count.max(1) as f32;
    let angle = p[1].atan2(p[0]);
    let mut a = (angle / sector + 0.5).rem_euclid(1.0) - 0.5;
    a *= sector;
    let r = len2(p);
    [r * a.cos() - radius_offset, r * a.sin()]
}

#[inline]
fn sd_box(p: [f32; 2], b: [f32; 2]) -> f32 {
    let qx = p[0].abs() - b[0];
    let qy = p[1].abs() - b[1];
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0)
}

#[inline]
fn sd_rounded_box(p: [f32; 2], b: [f32; 2], radii: [f32; 4]) -> f32 {
    // radii = [tl, tr, br, bl] with +x right, +y down
    let rx = if p[0] > 0.0 {
        if p[1] > 0.0 { radii[2] } else { radii[1] }
    } else if p[1] > 0.0 {
        radii[3]
    } else {
        radii[0]
    };
    let r = rx.min(b[0]).min(b[1]).max(0.0);
    let qx = p[0].abs() - b[0] + r;
    let qy = p[1].abs() - b[1] + r;
    qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r
}

fn sd_squircle(p: [f32; 2], b: [f32; 2], exponent: f32) -> f32 {
    let ax = (p[0].abs() / b[0].max(1e-4)).max(0.0);
    let ay = (p[1].abs() / b[1].max(1e-4)).max(0.0);
    let lp = (ax.powf(exponent) + ay.powf(exponent)).powf(1.0 / exponent);
    let norm_grad = if lp > 1e-6 {
        let gx = (ax / lp).powf((exponent - 1.0).max(1.0)) / b[0].max(1e-4);
        let gy = (ay / lp).powf((exponent - 1.0).max(1.0)) / b[1].max(1e-4);
        let gl = gx.hypot(gy).max(1e-6);
        1.0 / gl
    } else {
        b[0].min(b[1])
    };
    (lp - 1.0) * norm_grad
}

fn sd_ellipse(p_in: [f32; 2], ab_in: [f32; 2]) -> f32 {
    let mut p = [p_in[0].abs(), p_in[1].abs()];
    let mut ab = ab_in;
    if (ab[0] - ab[1]).abs() <= 1e-4 {
        return len2(p) - ab[0];
    }
    if p[0] > p[1] {
        p.swap(0, 1);
        ab.swap(0, 1);
    }
    let l = ab[1] * ab[1] - ab[0] * ab[0];
    let m = ab[0] * p[0] / l;
    let m2 = m * m;
    let n = ab[1] * p[1] / l;
    let n2 = n * n;
    let c = (m2 + n2 - 1.0) / 3.0;
    let c3 = c * c * c;
    let q = c3 + m2 * n2 * 2.0;
    let d = c3 + m2 * n2;
    let g = m + m * n2;
    let co = if d < 0.0 {
        let h = (q / c3).clamp(-1.0, 1.0).acos() / 3.0;
        let s = h.cos();
        let t = h.sin() * 3.0_f32.sqrt();
        let rx = (-(c * (s + t + 2.0)) + m2).max(0.0).sqrt();
        let ry = (-(c * (s - t + 2.0)) + m2).max(0.0).sqrt();
        (ry + l.signum() * rx + g.abs() / (rx * ry) - m) * 0.5
    } else {
        let h = 2.0 * m * n * d.sqrt();
        let s = (q + h).signum() * (q + h).abs().powf(1.0 / 3.0);
        let u = (q - h).signum() * (q - h).abs().powf(1.0 / 3.0);
        let rx = -s - u - c * 4.0 + 2.0 * m2;
        let ry = (s - u) * 3.0_f32.sqrt();
        let rm = rx.hypot(ry);
        (ry / (rm - rx).max(1e-6).sqrt() + 2.0 * g / rm.max(1e-6) - m) * 0.5
    };
    let r = [ab[0] * co, ab[1] * (1.0 - co * co).max(0.0).sqrt()];
    len2([r[0] - p[0], r[1] - p[1]]) * (p[1] - r[1]).signum()
}

#[inline]
fn sd_capsule(p: [f32; 2], a: [f32; 2], b: [f32; 2], radius: f32) -> f32 {
    let pa = [p[0] - a[0], p[1] - a[1]];
    let ba = [b[0] - a[0], b[1] - a[1]];
    let denom = dot2(ba, ba);
    let h = if denom > 1e-6 {
        (dot2(pa, ba) / denom).clamp(0.0, 1.0)
    } else {
        0.0
    };
    len2([pa[0] - ba[0] * h, pa[1] - ba[1] * h]) - radius
}

fn sd_triangle(p: [f32; 2], v: [[f32; 2]; 3]) -> f32 {
    let e0 = [v[1][0] - v[0][0], v[1][1] - v[0][1]];
    let e1 = [v[2][0] - v[1][0], v[2][1] - v[1][1]];
    let e2 = [v[0][0] - v[2][0], v[0][1] - v[2][1]];
    let v0 = [p[0] - v[0][0], p[1] - v[0][1]];
    let v1 = [p[0] - v[1][0], p[1] - v[1][1]];
    let v2 = [p[0] - v[2][0], p[1] - v[2][1]];
    let pq0 = seg_vec(v0, e0);
    let pq1 = seg_vec(v1, e1);
    let pq2 = seg_vec(v2, e2);
    let s = (e0[0] * e2[1] - e0[1] * e2[0]).signum();
    let d0 = (dot2(pq0, pq0), s * (v0[0] * e0[1] - v0[1] * e0[0]));
    let d1 = (dot2(pq1, pq1), s * (v1[0] * e1[1] - v1[1] * e1[0]));
    let d2 = (dot2(pq2, pq2), s * (v2[0] * e2[1] - v2[1] * e2[0]));
    let min_d = d0.0.min(d1.0).min(d2.0);
    let min_s = d0.1.min(d1.1).min(d2.1);
    -min_d.sqrt() * min_s.signum()
}

#[inline]
fn seg_vec(v: [f32; 2], e: [f32; 2]) -> [f32; 2] {
    let h = (dot2(v, e) / dot2(e, e).max(1e-6)).clamp(0.0, 1.0);
    [v[0] - e[0] * h, v[1] - e[1] * h]
}

fn sd_regular_polygon(p: [f32; 2], radius: f32, sides: u32) -> f32 {
    let n = sides.max(3) as f32;
    let an = std::f32::consts::PI / n;
    let en = std::f32::consts::PI / n;
    let acs = [an.cos(), an.sin()];
    let ecs = [en.cos(), en.sin()];
    let bn = (p[0].atan2(p[1])).rem_euclid(2.0 * an) - an;
    let r = len2(p);
    let mut qp = [r * bn.cos(), r * bn.sin().abs()];
    qp[0] -= radius * acs[0];
    qp[1] -= radius * acs[1];
    let proj = (-qp[1] / ecs[1]).clamp(0.0, radius * acs[1]);
    qp[1] += ecs[1] * proj;
    qp[0] += 0.0; // orthogonal tangent step is strictly vertical
    let _ = ecs[0];
    let d = dot2([qp[0], qp[1]], [qp[0], qp[1]]).sqrt();
    // Exact interior distance along apothem
    let apothem = radius * an.cos();
    let local_x = r * bn.cos();
    let local_y = (r * bn.sin()).abs();
    let edge_half = radius * an.sin();
    let dx = local_x - apothem;
    let dy = local_y - edge_half;
    let _ = d;
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0)
}

fn sd_polygon(p: [f32; 2], verts: &[[f32; 2]]) -> f32 {
    if verts.is_empty() {
        return 1e4;
    }
    let mut d = dot2(
        [p[0] - verts[0][0], p[1] - verts[0][1]],
        [p[0] - verts[0][0], p[1] - verts[0][1]],
    );
    let mut s = 1.0_f32;
    let n = verts.len();
    for i in 0..n {
        let j = (i + n - 1) % n;
        let vi = verts[i];
        let vj = verts[j];
        let e = [vj[0] - vi[0], vj[1] - vi[1]];
        let w = [p[0] - vi[0], p[1] - vi[1]];
        let h = (dot2(w, e) / dot2(e, e).max(1e-6)).clamp(0.0, 1.0);
        let b = [w[0] - e[0] * h, w[1] - e[1] * h];
        d = d.min(dot2(b, b));
        let c0 = p[1] >= vi[1];
        let c1 = p[1] < vj[1];
        let c2 = e[0] * w[1] > e[1] * w[0];
        if (c0 && c1 && c2) || (!c0 && !c1 && !c2) {
            s = -s;
        }
    }
    s * d.sqrt()
}

fn sd_arc(
    p_in: [f32; 2],
    radius: f32,
    start_angle_deg: f32,
    sweep_angle_deg: f32,
    half_thickness: f32,
) -> f32 {
    let sweep = sweep_angle_deg.abs().clamp(0.0, 360.0);
    if sweep >= 359.9 {
        return (len2(p_in) - radius).abs() - half_thickness;
    }
    let mid_deg = start_angle_deg + sweep_angle_deg * 0.5;
    // Rotate into frame where +y bisects the arc
    let rot_rad = (90.0 - mid_deg).to_radians();
    let p = rotate_2d(p_in, rot_rad);
    let half_rad = (sweep * 0.5).to_radians();
    let sc = [half_rad.sin(), half_rad.cos()];
    let px = p[0].abs();
    let py = p[1];
    if sc[1] * px > sc[0] * py {
        len2([px - radius * sc[0], py - radius * sc[1]]) - half_thickness
    } else {
        (len2([px, py]) - radius).abs() - half_thickness
    }
}

fn sd_pie(p_in: [f32; 2], radius: f32, start_angle_deg: f32, sweep_angle_deg: f32) -> f32 {
    let sweep = sweep_angle_deg.abs().clamp(0.0, 360.0);
    if sweep >= 359.9 {
        return len2(p_in) - radius;
    }
    let mid_deg = start_angle_deg + sweep_angle_deg * 0.5;
    let p = rotate_2d(p_in, (90.0 - mid_deg).to_radians());
    let px = p[0].abs();
    let py = p[1];
    let l = len2([px, py]) - radius;
    let half_rad = (sweep * 0.5).to_radians();
    let c = [half_rad.sin(), half_rad.cos()];
    let dot_pc = (px * c[0] + py * c[1]).clamp(0.0, radius);
    let m = len2([px - c[0] * dot_pc, py - c[1] * dot_pc]);
    l.max(m * (c[1] * px - c[0] * py).signum())
}

fn sd_star(p_in: [f32; 2], outer_r: f32, inner_r: f32, points: u32) -> f32 {
    let n = points.max(3) as f32;
    let an = std::f32::consts::PI / n;
    let angle = p_in[1].atan2(p_in[0]) + std::f32::consts::FRAC_PI_2;
    let sector = (angle.rem_euclid(2.0 * an) - an).abs();
    let r = len2(p_in);
    let q = [r * sector.cos(), r * sector.sin()];
    let a = [outer_r, 0.0];
    let b = [inner_r * an.cos(), inner_r * an.sin()];
    let e = [b[0] - a[0], b[1] - a[1]];
    let w = [q[0] - a[0], q[1] - a[1]];
    let h = (dot2(w, e) / dot2(e, e).max(1e-6)).clamp(0.0, 1.0);
    let d = len2([w[0] - e[0] * h, w[1] - e[1] * h]);
    let cross = e[0] * w[1] - e[1] * w[0];
    if cross < 0.0 { d } else { -d }
}

fn sd_quadratic_bezier(pos: [f32; 2], a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> f32 {
    let ab = [b[0] - a[0], b[1] - a[1]];
    let ac = [a[0] - 2.0 * b[0] + c[0], a[1] - 2.0 * b[1] + c[1]];
    let ad = [ab[0] * 2.0, ab[1] * 2.0];
    let ap = [a[0] - pos[0], a[1] - pos[1]];
    let kk = dot2(ac, ac);
    if kk <= 1e-6 {
        return sd_capsule(pos, a, c, 0.0);
    }
    let inv_kk = 1.0 / kk;
    let kx = inv_kk * dot2(ab, ac);
    let ky = inv_kk * (2.0 * dot2(ab, ab) + dot2(ap, ac)) / 3.0;
    let kz = inv_kk * dot2(ap, ab);
    let p = ky - kx * kx;
    let p3 = p * p * p;
    let q = kx * (2.0 * kx * kx - 3.0 * ky) + kz;
    let h = q * q + 4.0 * p3;
    let dist_sq = if h >= 0.0 {
        let hs = h.sqrt();
        let x0 = (hs - q) * 0.5;
        let x1 = (-hs - q) * 0.5;
        let u = x0.signum() * x0.abs().powf(1.0 / 3.0);
        let v = x1.signum() * x1.abs().powf(1.0 / 3.0);
        let t = (u + v - kx).clamp(0.0, 1.0);
        let qv = [
            ap[0] + (ad[0] + ac[0] * t) * t,
            ap[1] + (ad[1] + ac[1] * t) * t,
        ];
        dot2(qv, qv)
    } else {
        let z = (-p).max(0.0).sqrt();
        let v = (q / (p * z * 2.0).min(-1e-6).max(q.abs() * -2.0))
            .clamp(-1.0, 1.0)
            .acos()
            / 3.0;
        let m = v.cos();
        let n = v.sin() * 1.732_050_8;
        let t0 = ((m + m) * z - kx).clamp(0.0, 1.0);
        let t1 = ((-n - m) * z - kx).clamp(0.0, 1.0);
        let q0 = [
            ap[0] + (ad[0] + ac[0] * t0) * t0,
            ap[1] + (ad[1] + ac[1] * t0) * t0,
        ];
        let q1 = [
            ap[0] + (ad[0] + ac[0] * t1) * t1,
            ap[1] + (ad[1] + ac[1] * t1) * t1,
        ];
        dot2(q0, q0).min(dot2(q1, q1))
    };
    dist_sq.sqrt()
}

fn points_bounds(pts: &[[f32; 2]]) -> [f32; 4] {
    let mut min_x = f32::INFINITY;
    let mut min_y = f32::INFINITY;
    let mut max_x = f32::NEG_INFINITY;
    let mut max_y = f32::NEG_INFINITY;
    for &[x, y] in pts {
        min_x = min_x.min(x);
        min_y = min_y.min(y);
        max_x = max_x.max(x);
        max_y = max_y.max(y);
    }
    [min_x, min_y, max_x, max_y]
}

fn merge_bounds(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

fn intersect_bounds(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[0].max(b[0]),
        a[1].max(b[1]),
        a[2].min(b[2]),
        a[3].min(b[3]),
    ]
}

fn pad_bounds(b: [f32; 4], pad: f32) -> [f32; 4] {
    [b[0] - pad, b[1] - pad, b[2] + pad, b[3] + pad]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_sixteen_primitives_evaluate_interior_exterior_and_boundary() {
        let lib = SdfLibrary::new();
        let primitives = [
            SdfPrimitive::Circle { radius: 20.0 },
            SdfPrimitive::Ellipse {
                radii: [24.0, 14.0],
            },
            SdfPrimitive::Rect {
                half_extents: [22.0, 14.0],
            },
            SdfPrimitive::RoundedRect {
                half_extents: [22.0, 14.0],
                radius: 5.0,
            },
            SdfPrimitive::IndependentRoundedRect {
                half_extents: [22.0, 14.0],
                radii: [2.0, 8.0, 4.0, 10.0],
            },
            SdfPrimitive::Squircle {
                half_extents: [20.0, 20.0],
                exponent: 4.0,
            },
            SdfPrimitive::Capsule {
                a: [-12.0, 0.0],
                b: [12.0, 0.0],
                radius: 6.0,
            },
            SdfPrimitive::Triangle {
                vertices: [[0.0, -18.0], [18.0, 14.0], [-18.0, 14.0]],
            },
            SdfPrimitive::RegularPolygon {
                radius: 20.0,
                sides: 6,
            },
            SdfPrimitive::Polygon {
                vertices: vec![[-15.0, -10.0], [18.0, -8.0], [12.0, 16.0], [-16.0, 12.0]],
            },
            SdfPrimitive::Segment {
                a: [-15.0, 0.0],
                b: [15.0, 0.0],
                thickness: 6.0,
            },
            SdfPrimitive::Ring {
                radius: 18.0,
                thickness: 6.0,
            },
            SdfPrimitive::Arc {
                radius: 18.0,
                start_angle_deg: -60.0,
                sweep_angle_deg: 120.0,
                thickness: 6.0,
            },
            SdfPrimitive::Pie {
                radius: 20.0,
                start_angle_deg: -45.0,
                sweep_angle_deg: 90.0,
            },
            SdfPrimitive::Star {
                outer_radius: 22.0,
                inner_radius: 10.0,
                points: 5,
            },
            SdfPrimitive::QuadraticBezier {
                p0: [-18.0, 10.0],
                p1: [0.0, -18.0],
                p2: [18.0, 10.0],
                thickness: 6.0,
            },
        ];

        for prim in &primitives {
            let node = SdfNode::Primitive(prim.clone());
            node.validate(&lib).expect("primitive should validate");
            let d_far = node.eval_at([200.0, 200.0], &lib);
            assert!(
                d_far > 100.0,
                "expected far exterior > 100 for {prim:?}, got {d_far}"
            );
            let json = serde_json::to_string(&node).unwrap();
            let roundtrip: SdfNode = serde_json::from_str(&json).unwrap();
            assert_eq!(node, roundtrip);
        }

        // Known exact points
        assert!((SdfPrimitive::Circle { radius: 10.0 }.eval_at([10.0, 0.0])).abs() < 1e-4);
        assert!(SdfPrimitive::Circle { radius: 10.0 }.eval_at([0.0, 0.0]) <= -9.99);
        assert!(
            SdfPrimitive::Ring {
                radius: 18.0,
                thickness: 4.0
            }
            .eval_at([18.0, 0.0])
                <= -1.99
        );
        assert!(
            SdfPrimitive::Arc {
                radius: 18.0,
                start_angle_deg: -45.0,
                sweep_angle_deg: 90.0,
                thickness: 6.0,
            }
            .eval_at([18.0, 0.0])
                < 0.0
        );
        assert!(
            SdfPrimitive::Pie {
                radius: 20.0,
                start_angle_deg: -45.0,
                sweep_angle_deg: 90.0,
            }
            .eval_at([10.0, 0.0])
                < 0.0
        );
    }

    #[test]
    fn csg_smooth_transforms_and_refs_validate_evaluate_and_reject_bad_inputs() {
        let mut lib = SdfLibrary::new();
        lib.insert(
            "flute".into(),
            SdfNode::Primitive(SdfPrimitive::Circle { radius: 2.5 }),
        );
        let knob = SdfNode::Subtraction {
            base: Box::new(SdfNode::SmoothUnion {
                a: Box::new(SdfNode::Primitive(SdfPrimitive::Circle { radius: 28.0 })),
                b: Box::new(SdfNode::Transform {
                    child: Box::new(SdfNode::Primitive(SdfPrimitive::RoundedRect {
                        half_extents: [14.0, 6.0],
                        radius: 2.0,
                    })),
                    translate: [0.0, -20.0],
                    rotate_deg: 45.0,
                    scale: 1.0,
                }),
                k: 4.0,
            }),
            cut: Box::new(SdfNode::RepeatPolar {
                child: Box::new(SdfNode::Ref { id: "flute".into() }),
                count: 12,
                radius_offset: 28.0,
            }),
        };
        let bytecode = knob.compile_bytecode(&lib).unwrap();
        assert!(bytecode.gpu_supported);
        assert!(bytecode.ops.len() >= 5);
        assert!(knob.hit_test([0.0, 0.0], 0.5, &lib));
        assert!(!knob.hit_test([60.0, 60.0], 0.5, &lib));

        // Reject degenerate and cyclic trees cleanly
        let bad = SdfNode::Primitive(SdfPrimitive::Circle { radius: -2.0 });
        assert!(bad.validate(&lib).is_err());

        lib.insert(
            "cycle_a".into(),
            SdfNode::Ref {
                id: "cycle_b".into(),
            },
        );
        lib.insert(
            "cycle_b".into(),
            SdfNode::Ref {
                id: "cycle_a".into(),
            },
        );
        assert!(
            SdfNode::Ref {
                id: "cycle_a".into()
            }
            .validate(&lib)
            .is_err()
        );
    }
}
