//! Toolkit-independent Procedural Texture Library and Height/Normal Map Evaluators.
//!
//! Provides 18 composable deterministic procedural generators, bounded parameters,
//! coordinate-space transforms, and height-to-normal perturbation without requiring
//! external image assets or altering canonical layout/hit-testing geometry.

use serde::{Deserialize, Serialize};

pub const MAX_PROCEDURAL_TEXTURE_LAYERS: usize = 4;
pub const MAX_TEXTURE_OCTAVES: u8 = 8;

/// Coordinate space in which procedural texture & height coordinates are evaluated.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextureCoordinateSpace {
    /// Normalized `[0..=1]` surface coordinates scaled by `scale_px`.
    SurfaceLocal,
    /// Panel-relative local pixel coordinates (`point_px`).
    #[default]
    PanelSpace,
    /// Viewport / world pixel coordinates.
    WorldPx,
}

/// 18 deterministic procedural texture pattern generators.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProceduralTextureKind {
    ValueNoise,
    GradientPerlin,
    Simplex2D,
    Fbm,
    WorleyVoronoi,
    DirectionalGrain,
    #[default]
    BrushedMetal,
    Knurling,
    MachinedGrooves,
    WoodGrain,
    MarbleVeins,
    FabricWeave,
    LeatherGrain,
    RubberMicrograin,
    CarbonFiber,
    Stipple,
    WeatheringPatina,
    ScanlinesPhosphor,
}

impl ProceduralTextureKind {
    pub const ALL: [Self; 18] = [
        Self::ValueNoise,
        Self::GradientPerlin,
        Self::Simplex2D,
        Self::Fbm,
        Self::WorleyVoronoi,
        Self::DirectionalGrain,
        Self::BrushedMetal,
        Self::Knurling,
        Self::MachinedGrooves,
        Self::WoodGrain,
        Self::MarbleVeins,
        Self::FabricWeave,
        Self::LeatherGrain,
        Self::RubberMicrograin,
        Self::CarbonFiber,
        Self::Stipple,
        Self::WeatheringPatina,
        Self::ScanlinesPhosphor,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::ValueNoise => "Value Noise",
            Self::GradientPerlin => "Gradient Perlin",
            Self::Simplex2D => "Simplex 2D",
            Self::Fbm => "Fractal Brownian Motion",
            Self::WorleyVoronoi => "Worley / Voronoi",
            Self::DirectionalGrain => "Directional Grain",
            Self::BrushedMetal => "Brushed Metal",
            Self::Knurling => "Knurling",
            Self::MachinedGrooves => "Machined Grooves",
            Self::WoodGrain => "Wood Grain",
            Self::MarbleVeins => "Marble Veins",
            Self::FabricWeave => "Fabric Weave",
            Self::LeatherGrain => "Leather Grain",
            Self::RubberMicrograin => "Rubber Micrograin",
            Self::CarbonFiber => "Carbon Fiber",
            Self::Stipple => "Stipple",
            Self::WeatheringPatina => "Weathering / Patina",
            Self::ScanlinesPhosphor => "Scanlines / Phosphor",
        }
    }
}

/// One composable layer in a `ProceduralTextureSpec`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProceduralTextureLayer {
    #[serde(default)]
    pub kind: ProceduralTextureKind,
    #[serde(default = "default_scale_px")]
    pub scale_px: f32,
    #[serde(default)]
    pub rotation_deg: f32,
    #[serde(default = "default_intensity")]
    pub intensity: f32,
    #[serde(default = "default_octaves")]
    pub octaves: u8,
    #[serde(default = "default_seed")]
    pub seed: u32,
    #[serde(default)]
    pub phase: f32,
    #[serde(default = "default_one")]
    pub albedo_weight: f32,
    #[serde(default)]
    pub roughness_weight: f32,
    #[serde(default)]
    pub metallic_weight: f32,
    #[serde(default = "default_half")]
    pub height_weight: f32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary_color: Option<String>,
}

fn default_scale_px() -> f32 {
    8.0
}
fn default_intensity() -> f32 {
    0.25
}
fn default_octaves() -> u8 {
    3
}
fn default_seed() -> u32 {
    1337
}
fn default_one() -> f32 {
    1.0
}
fn default_half() -> f32 {
    0.5
}

impl Default for ProceduralTextureLayer {
    fn default() -> Self {
        Self {
            kind: ProceduralTextureKind::BrushedMetal,
            scale_px: default_scale_px(),
            rotation_deg: 0.0,
            intensity: default_intensity(),
            octaves: default_octaves(),
            seed: default_seed(),
            phase: 0.0,
            albedo_weight: 1.0,
            roughness_weight: 0.2,
            metallic_weight: 0.0,
            height_weight: 0.4,
            secondary_color: None,
        }
    }
}

impl ProceduralTextureLayer {
    pub fn validate(&self) -> Result<(), String> {
        if !self.scale_px.is_finite() || !(0.25..=2048.0).contains(&self.scale_px) {
            return Err("ProceduralTextureLayer scale_px must be finite in 0.25..=2048".into());
        }
        if !self.rotation_deg.is_finite()
            || !self.phase.is_finite()
            || !self.intensity.is_finite()
            || !(0.0..=2.0).contains(&self.intensity)
        {
            return Err("ProceduralTextureLayer intensity/rotation/phase out of bounds".into());
        }
        if !(1..=MAX_TEXTURE_OCTAVES).contains(&self.octaves) {
            return Err(format!(
                "ProceduralTextureLayer octaves must be in 1..={MAX_TEXTURE_OCTAVES}"
            ));
        }
        for (name, val) in [
            ("albedo_weight", self.albedo_weight),
            ("roughness_weight", self.roughness_weight),
            ("metallic_weight", self.metallic_weight),
            ("height_weight", self.height_weight),
        ] {
            if !val.is_finite() || !(-2.0..=2.0).contains(&val) {
                return Err(format!(
                    "ProceduralTextureLayer {name} must be finite in -2..=2"
                ));
            }
        }
        Ok(())
    }
}

/// Composable stack of up to 4 procedural texture layers.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProceduralTextureSpec {
    #[serde(default)]
    pub coordinate_space: TextureCoordinateSpace,
    #[serde(default)]
    pub layers: Vec<ProceduralTextureLayer>,
}

impl ProceduralTextureSpec {
    pub fn single(layer: ProceduralTextureLayer) -> Self {
        Self {
            coordinate_space: TextureCoordinateSpace::PanelSpace,
            layers: vec![layer],
        }
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.layers.len() > MAX_PROCEDURAL_TEXTURE_LAYERS {
            return Err(format!(
                "ProceduralTextureSpec supports at most {MAX_PROCEDURAL_TEXTURE_LAYERS} layers"
            ));
        }
        for layer in &self.layers {
            layer.validate()?;
        }
        Ok(())
    }
}

/// Output sample produced by evaluating a `ProceduralTextureSpec`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ProceduralTextureSample {
    pub albedo_delta: f32,
    pub roughness_delta: f32,
    pub metallic_delta: f32,
    pub height: f32,
    pub tint_mix: f32,
}

/// Height/bump mapping pattern kind (presentation-only surface relief).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HeightFieldKind {
    #[default]
    Smooth,
    BrushedGrooves,
    MachinedRings,
    DiamondKnurl,
    LinearKnurl,
    EngravedBorder,
    CurvedDome,
    CurvedCylinder,
    StippleDimples,
}

impl HeightFieldKind {
    pub const ALL: [Self; 9] = [
        Self::Smooth,
        Self::BrushedGrooves,
        Self::MachinedRings,
        Self::DiamondKnurl,
        Self::LinearKnurl,
        Self::EngravedBorder,
        Self::CurvedDome,
        Self::CurvedCylinder,
        Self::StippleDimples,
    ];
}

/// Presentation-only height/normal bump specification.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HeightMapSpec {
    #[serde(default)]
    pub kind: HeightFieldKind,
    #[serde(default = "default_height_strength")]
    pub strength: f32,
    #[serde(default = "default_scale_px")]
    pub scale_px: f32,
    #[serde(default)]
    pub rotation_deg: f32,
    #[serde(default = "default_seed")]
    pub seed: u32,
    #[serde(default = "default_bump_px")]
    pub bump_height_px: f32,
    #[serde(default)]
    pub invert: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture_asset_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub normal_map_asset_id: Option<String>,
}

fn default_height_strength() -> f32 {
    0.5
}
fn default_bump_px() -> f32 {
    1.5
}

impl Default for HeightMapSpec {
    fn default() -> Self {
        Self {
            kind: HeightFieldKind::Smooth,
            strength: default_height_strength(),
            scale_px: default_scale_px(),
            rotation_deg: 0.0,
            seed: default_seed(),
            bump_height_px: default_bump_px(),
            invert: false,
            texture_asset_id: None,
            normal_map_asset_id: None,
        }
    }
}

impl HeightMapSpec {
    pub fn validate(&self) -> Result<(), String> {
        if !self.strength.is_finite()
            || !(0.0..=4.0).contains(&self.strength)
            || !self.scale_px.is_finite()
            || !(0.5..=2048.0).contains(&self.scale_px)
            || !self.rotation_deg.is_finite()
            || !self.bump_height_px.is_finite()
            || !(0.0..=32.0).contains(&self.bump_height_px)
        {
            return Err("HeightMapSpec has out-of-range or nonfinite parameters".into());
        }
        Ok(())
    }
}

#[inline]
fn hash_u32(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7FEB_352D);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846C_A68B);
    x ^= x >> 16;
    x
}

#[inline]
fn hash_2d(ix: i32, iy: i32, seed: u32) -> f32 {
    let h = hash_u32(
        (ix as u32).wrapping_mul(0x9E37_79B9)
            ^ (iy as u32).wrapping_mul(0x85EB_CA6B)
            ^ seed.wrapping_mul(0xC2B2_AE35),
    );
    (h & 0xFFFF) as f32 / 65535.0
}

#[inline]
fn hash_2d_vec(ix: i32, iy: i32, seed: u32) -> [f32; 2] {
    let h1 = hash_u32(
        (ix as u32).wrapping_mul(0x9E37_79B9) ^ (iy as u32).wrapping_mul(0x85EB_CA6B) ^ seed,
    );
    let ang = ((h1 & 0xFFFF) as f32 / 65535.0) * std::f32::consts::TAU;
    [ang.cos(), ang.sin()]
}

#[inline]
fn smooth5(t: f32) -> f32 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

#[inline]
fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn value_noise_2d(x: f32, y: f32, seed: u32) -> f32 {
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let u = fx * fx * (3.0 - 2.0 * fx);
    let v = fy * fy * (3.0 - 2.0 * fy);
    let n00 = hash_2d(x0, y0, seed);
    let n10 = hash_2d(x0 + 1, y0, seed);
    let n01 = hash_2d(x0, y0 + 1, seed);
    let n11 = hash_2d(x0 + 1, y0 + 1, seed);
    lerp(lerp(n00, n10, u), lerp(n01, n11, u), v)
}

fn gradient_perlin_2d(x: f32, y: f32, seed: u32) -> f32 {
    let x0 = x.floor() as i32;
    let y0 = y.floor() as i32;
    let fx = x - x0 as f32;
    let fy = y - y0 as f32;
    let u = smooth5(fx);
    let v = smooth5(fy);

    let g00 = hash_2d_vec(x0, y0, seed);
    let g10 = hash_2d_vec(x0 + 1, y0, seed);
    let g01 = hash_2d_vec(x0, y0 + 1, seed);
    let g11 = hash_2d_vec(x0 + 1, y0 + 1, seed);

    let d00 = g00[0] * fx + g00[1] * fy;
    let d10 = g10[0] * (fx - 1.0) + g10[1] * fy;
    let d01 = g01[0] * fx + g01[1] * (fy - 1.0);
    let d11 = g11[0] * (fx - 1.0) + g11[1] * (fy - 1.0);

    (lerp(lerp(d00, d10, u), lerp(d01, d11, u), v) * std::f32::consts::FRAC_1_SQRT_2 + 0.5)
        .clamp(0.0, 1.0)
}

fn simplex_2d(x: f32, y: f32, seed: u32) -> f32 {
    const F2: f32 = 0.366_025_4;
    const G2: f32 = 0.211_324_87;
    let s = (x + y) * F2;
    let i = (x + s).floor() as i32;
    let j = (y + s).floor() as i32;
    let t = (i + j) as f32 * G2;
    let x0 = x - (i as f32 - t);
    let y0 = y - (j as f32 - t);
    let (i1, j1) = if x0 > y0 { (1, 0) } else { (0, 1) };
    let x1 = x0 - i1 as f32 + G2;
    let y1 = y0 - j1 as f32 + G2;
    let x2 = x0 - 1.0 + 2.0 * G2;
    let y2 = y0 - 1.0 + 2.0 * G2;

    let contrib = |cx: f32, cy: f32, gi: i32, gj: i32| -> f32 {
        let t0 = 0.5 - cx * cx - cy * cy;
        if t0 <= 0.0 {
            0.0
        } else {
            let g = hash_2d_vec(gi, gj, seed);
            let t2 = t0 * t0;
            t2 * t2 * (g[0] * cx + g[1] * cy)
        }
    };
    let n = contrib(x0, y0, i, j) + contrib(x1, y1, i + i1, j + j1) + contrib(x2, y2, i + 1, j + 1);
    (0.5 + 35.0 * n).clamp(0.0, 1.0)
}

fn fbm_2d(x: f32, y: f32, octaves: u8, seed: u32) -> f32 {
    let mut sum = 0.0;
    let mut amp = 0.5;
    let mut freq = 1.0;
    let mut norm = 0.0;
    let oct = octaves.clamp(1, MAX_TEXTURE_OCTAVES);
    for o in 0..oct {
        sum += gradient_perlin_2d(x * freq, y * freq, seed.wrapping_add(u32::from(o) * 97)) * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.03;
    }
    if norm > 1e-5 { sum / norm } else { 0.5 }
}

fn worley_2d(x: f32, y: f32, seed: u32) -> (f32, f32) {
    let ix = x.floor() as i32;
    let iy = y.floor() as i32;
    let mut d1 = 99.0_f32;
    let mut d2 = 99.0_f32;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let cx = ix + dx;
            let cy = iy + dy;
            let px = cx as f32 + hash_2d(cx, cy, seed);
            let py = cy as f32 + hash_2d(cx, cy, seed ^ 0xA511_E9B3);
            let dist = ((px - x) * (px - x) + (py - y) * (py - y)).sqrt();
            if dist < d1 {
                d2 = d1;
                d1 = dist;
            } else if dist < d2 {
                d2 = dist;
            }
        }
    }
    (d1.clamp(0.0, 1.4), (d2 - d1).clamp(0.0, 1.4))
}

fn rotate_2d(p: [f32; 2], angle_deg: f32) -> [f32; 2] {
    let (s, c) = angle_deg.to_radians().sin_cos();
    [p[0] * c - p[1] * s, p[0] * s + p[1] * c]
}

fn eval_single_generator(
    p: [f32; 2],
    kind: ProceduralTextureKind,
    scale_px: f32,
    octaves: u8,
    seed: u32,
    phase: f32,
) -> (f32, f32) {
    let sc = scale_px.max(0.25);
    let sx = p[0] / sc + phase;
    let sy = p[1] / sc;
    match kind {
        ProceduralTextureKind::ValueNoise => {
            let v = value_noise_2d(sx, sy, seed);
            (v - 0.5, v)
        }
        ProceduralTextureKind::GradientPerlin => {
            let v = gradient_perlin_2d(sx, sy, seed);
            (v - 0.5, v)
        }
        ProceduralTextureKind::Simplex2D => {
            let v = simplex_2d(sx, sy, seed);
            (v - 0.5, v)
        }
        ProceduralTextureKind::Fbm => {
            let v = fbm_2d(sx, sy, octaves, seed);
            (v - 0.5, v)
        }
        ProceduralTextureKind::WorleyVoronoi => {
            let (d1, edge) = worley_2d(sx, sy, seed);
            let v = 1.0 - (d1 * 0.75 + (1.0 - edge) * 0.25).clamp(0.0, 1.0);
            (v - 0.5, v)
        }
        ProceduralTextureKind::DirectionalGrain => {
            let v = value_noise_2d(sx * 0.14, sy * 1.4, seed);
            (v - 0.5, v)
        }
        ProceduralTextureKind::BrushedMetal => {
            let streak = value_noise_2d(sx * 0.08, sy * 1.75, seed);
            let fine = value_noise_2d(sx * 0.35, sy * 4.2, seed ^ 0x3311) * 0.35;
            let v = (streak * 0.72 + fine).clamp(0.0, 1.0);
            (v - 0.48, v)
        }
        ProceduralTextureKind::Knurling => {
            let u = (p[0] + p[1]) / sc * std::f32::consts::TAU;
            let v_ = (p[0] - p[1]) / sc * std::f32::consts::TAU;
            let k = (u.cos() * v_.cos()).abs();
            (k - 0.45, k)
        }
        ProceduralTextureKind::MachinedGrooves => {
            let r = (p[0] * p[0] + p[1] * p[1]).sqrt() / sc + phase;
            let wave = 0.5 + 0.5 * (r * std::f32::consts::TAU).sin();
            (wave - 0.5, wave)
        }
        ProceduralTextureKind::WoodGrain => {
            let warp = fbm_2d(sx * 0.25, sy * 0.85, octaves.min(4), seed) * 3.6;
            let rings = ((sy * 0.65 + warp) * std::f32::consts::PI).sin() * 0.5 + 0.5;
            let fiber = value_noise_2d(sx * 2.4, sy * 0.2, seed ^ 0x9191) * 0.25;
            let v = (rings * 0.78 + fiber).clamp(0.0, 1.0);
            (v - 0.5, v)
        }
        ProceduralTextureKind::MarbleVeins => {
            let turb = fbm_2d(sx * 0.55, sy * 0.55, octaves.min(5), seed) * 4.8;
            let vein = (sx * 0.9 + sy * 0.4 + turb).sin().abs().powf(0.45);
            (vein - 0.5, vein)
        }
        ProceduralTextureKind::FabricWeave => {
            let wx = (sx * std::f32::consts::TAU).sin();
            let wy = (sy * std::f32::consts::TAU).sin();
            let checker = ((sx.floor() as i32 + sy.floor() as i32) & 1) == 0;
            let weave = if checker {
                0.5 + 0.35 * wx + 0.15 * wy
            } else {
                0.5 + 0.35 * wy + 0.15 * wx
            }
            .clamp(0.0, 1.0);
            (weave - 0.5, weave)
        }
        ProceduralTextureKind::LeatherGrain => {
            let (d1, edge) = worley_2d(sx * 1.15, sy * 1.15, seed);
            let crease = (1.0 - (edge * 4.5).clamp(0.0, 1.0)) * 0.45;
            let pebble = (1.0 - d1 * 0.55).clamp(0.0, 1.0);
            let v = (pebble - crease).clamp(0.0, 1.0);
            (v - 0.5, v)
        }
        ProceduralTextureKind::RubberMicrograin => {
            let g1 = value_noise_2d(sx * 1.8, sy * 1.8, seed);
            let g2 = value_noise_2d(sx * 4.1, sy * 4.1, seed ^ 0x55AA) * 0.35;
            let v = (g1 * 0.7 + g2).clamp(0.0, 1.0);
            (v - 0.5, v)
        }
        ProceduralTextureKind::CarbonFiber => {
            let gx = sx.rem_euclid(2.0);
            let gy = sy.rem_euclid(2.0);
            let diag = ((gx + gy) * 0.5).floor() as i32;
            let strand = if (diag & 1) == 0 {
                0.35 + 0.45 * (gx * std::f32::consts::PI).sin().abs()
            } else {
                0.22 + 0.40 * (gy * std::f32::consts::PI).sin().abs()
            }
            .clamp(0.0, 1.0);
            (strand - 0.45, strand)
        }
        ProceduralTextureKind::Stipple => {
            let cell_x = sx.floor() as i32;
            let cell_y = sy.floor() as i32;
            let fx = sx - cell_x as f32 - 0.5;
            let fy = sy - cell_y as f32 - 0.5;
            let jitter = hash_2d(cell_x, cell_y, seed);
            let r = (fx * fx + fy * fy).sqrt();
            let dot = if r < 0.18 + jitter * 0.18 { 1.0 } else { 0.15 };
            (dot - 0.45, dot)
        }
        ProceduralTextureKind::WeatheringPatina => {
            let blotch = fbm_2d(sx * 0.45, sy * 0.45, octaves.min(5), seed);
            let pits = (1.0 - worley_2d(sx * 1.4, sy * 1.4, seed ^ 0xBEEF).0).max(0.0);
            let v = (blotch * 0.72 + pits * 0.28).clamp(0.0, 1.0);
            (v - 0.45, v)
        }
        ProceduralTextureKind::ScanlinesPhosphor => {
            let scan = 0.5 + 0.5 * (sy * std::f32::consts::TAU + phase).sin();
            let subpixel = 0.78 + 0.22 * (sx * std::f32::consts::TAU * 1.5).cos();
            let v = (scan * subpixel).clamp(0.0, 1.0);
            (v - 0.5, v)
        }
    }
}

/// Evaluate all layers of a `ProceduralTextureSpec` at pixel/UV position.
pub fn evaluate_procedural_texture(
    point_px: [f32; 2],
    uv: [f32; 2],
    spec: &ProceduralTextureSpec,
) -> ProceduralTextureSample {
    if spec.layers.is_empty() {
        return ProceduralTextureSample::default();
    }
    let base_p = match spec.coordinate_space {
        TextureCoordinateSpace::SurfaceLocal => [uv[0] * 128.0, uv[1] * 128.0],
        TextureCoordinateSpace::PanelSpace | TextureCoordinateSpace::WorldPx => point_px,
    };
    let mut out = ProceduralTextureSample::default();
    for layer in spec.layers.iter().take(MAX_PROCEDURAL_TEXTURE_LAYERS) {
        let rp = rotate_2d(base_p, layer.rotation_deg);
        let (signed_val, unit_val) = eval_single_generator(
            rp,
            layer.kind,
            layer.scale_px,
            layer.octaves,
            layer.seed,
            layer.phase,
        );
        let amp = layer.intensity.clamp(0.0, 2.0);
        out.albedo_delta += signed_val * amp * layer.albedo_weight * 0.45;
        out.roughness_delta += signed_val * amp * layer.roughness_weight * 0.35;
        out.metallic_delta += signed_val * amp * layer.metallic_weight * 0.35;
        out.height += (unit_val - 0.5) * amp * layer.height_weight;
        out.tint_mix = (out.tint_mix + unit_val * amp * 0.5).clamp(0.0, 1.0);
    }
    out
}

/// Evaluate presentation-only procedural height field value in approximately `-1.0..=1.0`.
pub fn evaluate_height_field(
    point_px: [f32; 2],
    uv: [f32; 2],
    sdf_dist: f32,
    spec: &HeightMapSpec,
) -> f32 {
    if spec.strength <= 1e-5 {
        return 0.0;
    }
    let rp = rotate_2d(point_px, spec.rotation_deg);
    let sc = spec.scale_px.max(0.5);
    let raw = match spec.kind {
        HeightFieldKind::Smooth => 0.0,
        HeightFieldKind::BrushedGrooves => {
            value_noise_2d(rp[0] / (sc * 6.0), rp[1] / sc, spec.seed) - 0.5
        }
        HeightFieldKind::MachinedRings => {
            let r = (rp[0] * rp[0] + rp[1] * rp[1]).sqrt() / sc;
            0.5 * (r * std::f32::consts::TAU).sin()
        }
        HeightFieldKind::DiamondKnurl => {
            let a = ((rp[0] + rp[1]) / sc * std::f32::consts::TAU).sin();
            let b = ((rp[0] - rp[1]) / sc * std::f32::consts::TAU).sin();
            a * b * 0.65
        }
        HeightFieldKind::LinearKnurl => ((rp[0] / sc) * std::f32::consts::TAU).sin() * 0.55,
        HeightFieldKind::EngravedBorder => {
            let band = ((-sdf_dist - sc).abs() / (sc * 0.35).max(1.0)).clamp(0.0, 1.0);
            -(1.0 - band)
        }
        HeightFieldKind::CurvedDome => {
            let dx = (uv[0] - 0.5) * 2.0;
            let dy = (uv[1] - 0.5) * 2.0;
            (1.0 - (dx * dx + dy * dy).min(1.0)).sqrt()
        }
        HeightFieldKind::CurvedCylinder => {
            let dy = (uv[1] - 0.5) * 2.0;
            (1.0 - (dy * dy).min(1.0)).sqrt()
        }
        HeightFieldKind::StippleDimples => {
            let cx = (rp[0] / sc).fract() - 0.5;
            let cy = (rp[1] / sc).fract() - 0.5;
            let r = (cx * cx + cy * cy).sqrt();
            -(1.0 - (r / 0.35).clamp(0.0, 1.0))
        }
    };
    let signed = if spec.invert { -raw } else { raw };
    signed * spec.strength
}

/// Perturb an existing SDF bevel surface normal using height-field and procedural-texture
/// finite differences. Presentation-only; does not alter canonical layout or hit geometry.
pub fn perturb_normal_from_height(
    base_normal: [f32; 3],
    point_px: [f32; 2],
    uv: [f32; 2],
    sdf_dist: f32,
    height_spec: Option<&HeightMapSpec>,
    tex_spec: Option<&ProceduralTextureSpec>,
    normal_strength: f32,
) -> [f32; 3] {
    let has_height =
        height_spec.is_some_and(|h| h.kind != HeightFieldKind::Smooth && h.strength > 1e-4);
    let has_tex = tex_spec.is_some_and(|t| !t.layers.is_empty());
    if (!has_height && !has_tex) || normal_strength.abs() < 1e-4 {
        return base_normal;
    }
    let eps = 0.75;
    let sample_h = |p: [f32; 2]| -> f32 {
        let mut h = 0.0;
        if let Some(hs) = height_spec {
            h += evaluate_height_field(p, uv, sdf_dist, hs) * hs.bump_height_px;
        }
        if let Some(ts) = tex_spec {
            h += evaluate_procedural_texture(p, uv, ts).height;
        }
        h
    };
    let hx1 = sample_h([point_px[0] + eps, point_px[1]]);
    let hx0 = sample_h([point_px[0] - eps, point_px[1]]);
    let hy1 = sample_h([point_px[0], point_px[1] + eps]);
    let hy0 = sample_h([point_px[0], point_px[1] - eps]);
    let dx = ((hx1 - hx0) / (2.0 * eps)) * normal_strength;
    let dy = ((hy1 - hy0) / (2.0 * eps)) * normal_strength;

    let nx = base_normal[0] - dx;
    let ny = base_normal[1] - dy;
    let nz = base_normal[2].max(0.15);
    let len = (nx * nx + ny * ny + nz * nz).sqrt().max(1e-5);
    [nx / len, ny / len, nz / len]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_eighteen_procedural_generators_validate_and_produce_distinct_deterministic_samples() {
        let mut sigs = std::collections::BTreeSet::new();
        for kind in ProceduralTextureKind::ALL {
            let spec = ProceduralTextureSpec::single(ProceduralTextureLayer {
                kind,
                scale_px: 6.0,
                intensity: 0.65,
                seed: 42,
                ..Default::default()
            });
            spec.validate().expect("valid layer");
            let a = evaluate_procedural_texture([11.3, 17.7], [0.22, 0.37], &spec);
            let b = evaluate_procedural_texture([11.3, 17.7], [0.22, 0.37], &spec);
            assert_eq!(a, b, "generator {kind:?} must be deterministic");
            assert!(a.albedo_delta.is_finite() && a.height.is_finite());

            let s2 = evaluate_procedural_texture([29.1, 41.4], [0.61, 0.72], &spec);
            sigs.insert((
                kind.label(),
                (a.albedo_delta * 1000.0).round() as i32,
                (s2.albedo_delta * 1000.0).round() as i32,
            ));
        }
        assert_eq!(sigs.len(), 18);
    }

    #[test]
    fn height_field_perturbs_normal_without_nan_and_validates_bounds() {
        let h = HeightMapSpec {
            kind: HeightFieldKind::DiamondKnurl,
            strength: 1.2,
            scale_px: 5.0,
            bump_height_px: 2.0,
            ..Default::default()
        };
        h.validate().unwrap();
        let n = perturb_normal_from_height(
            [0.0, 0.0, 1.0],
            [14.2, 9.7],
            [0.3, 0.4],
            -4.0,
            Some(&h),
            None,
            1.0,
        );
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
        assert!((len - 1.0).abs() < 1e-4);
        assert!(n.iter().all(|v| v.is_finite()));

        let invalid = HeightMapSpec {
            strength: f32::NAN,
            ..Default::default()
        };
        assert!(invalid.validate().is_err());
    }
}
