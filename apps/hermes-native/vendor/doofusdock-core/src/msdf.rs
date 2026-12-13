//! Toolkit-independent MSDF / MTSDF Icon & Vector Glyph Evaluator.
//!
//! Provides bounded Multi-channel Signed Distance Field (MSDF) and Multi-channel +
//! True Signed Distance Field (MTSDF) decoding for crisp sharp-cornered icons and
//! vector assets without replacing Parley's established text-shaping/layout engine.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MSDF_ATLAS_SCHEMA_VERSION: u32 = 1;
pub const MAX_MSDF_ATLAS_DIM: u32 = 2048;
pub const MAX_MSDF_GLYPHS: usize = 1024;

/// Distance-field channel interpretation mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MsdfMode {
    /// Single-channel SDF (alpha or luminance).
    Sdf,
    /// Three-channel RGB median distance preserving sharp corners.
    #[default]
    Msdf,
    /// Three-channel RGB median distance + true single-channel SDF in Alpha for clean outer glows/strokes.
    Mtsdf,
}

/// Metrics for one glyph or vector icon inside an MSDF/MTSDF atlas.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MsdfGlyphMetric {
    pub id: String,
    /// `[u0, v0, u1, v1]` normalized in `0.0..=1.0`.
    pub uv_bounds: [f32; 4],
    #[serde(default = "default_px_range")]
    pub px_range: f32,
    #[serde(default = "default_advance")]
    pub advance_px: f32,
}

fn default_px_range() -> f32 {
    4.0
}
fn default_advance() -> f32 {
    24.0
}

impl MsdfGlyphMetric {
    pub fn validate(&self) -> Result<(), String> {
        if self.id.trim().is_empty() || self.id.len() > 128 {
            return Err("MsdfGlyphMetric id must be non-empty and <= 128 chars".into());
        }
        if !self
            .uv_bounds
            .iter()
            .all(|v| v.is_finite() && (0.0..=1.0).contains(v))
            || self.uv_bounds[2] <= self.uv_bounds[0]
            || self.uv_bounds[3] <= self.uv_bounds[1]
        {
            return Err(format!("MSDF glyph '{}' has invalid uv_bounds", self.id));
        }
        if !self.px_range.is_finite()
            || !(1.0..=64.0).contains(&self.px_range)
            || !self.advance_px.is_finite()
            || self.advance_px < 0.0
        {
            return Err(format!(
                "MSDF glyph '{}' has invalid range/advance",
                self.id
            ));
        }
        Ok(())
    }
}

/// Bounded declarative MSDF/MTSDF atlas metadata for sharp-cornered vector icons.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MsdfAtlasSpec {
    pub schema_version: u32,
    pub width: u32,
    pub height: u32,
    #[serde(default)]
    pub mode: MsdfMode,
    #[serde(default = "default_px_range")]
    pub px_range: f32,
    #[serde(default)]
    pub glyphs: BTreeMap<String, MsdfGlyphMetric>,
}

impl Default for MsdfAtlasSpec {
    fn default() -> Self {
        Self {
            schema_version: MSDF_ATLAS_SCHEMA_VERSION,
            width: 128,
            height: 128,
            mode: MsdfMode::Mtsdf,
            px_range: 4.0,
            glyphs: BTreeMap::new(),
        }
    }
}

impl MsdfAtlasSpec {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != MSDF_ATLAS_SCHEMA_VERSION {
            return Err(format!(
                "Unsupported MSDF atlas schema_version {}",
                self.schema_version
            ));
        }
        if self.width == 0
            || self.height == 0
            || self.width > MAX_MSDF_ATLAS_DIM
            || self.height > MAX_MSDF_ATLAS_DIM
        {
            return Err("MSDF atlas dimensions must be in 1..=2048".into());
        }
        if !self.px_range.is_finite() || !(1.0..=64.0).contains(&self.px_range) {
            return Err("MSDF atlas px_range must be in 1..=64".into());
        }
        if self.glyphs.len() > MAX_MSDF_GLYPHS {
            return Err(format!(
                "MSDF atlas exceeds MAX_MSDF_GLYPHS ({MAX_MSDF_GLYPHS})"
            ));
        }
        for (k, g) in &self.glyphs {
            if k != &g.id {
                return Err(format!("MSDF glyph key '{k}' mismatches id '{}'", g.id));
            }
            g.validate()?;
        }
        Ok(())
    }
}

/// Median of three channel values (core MSDF corner reconstruction operator).
#[inline]
pub fn median3(r: f32, g: f32, b: f32) -> f32 {
    r.min(g).max(r.max(g).min(b))
}

fn bilinear_rgba(rgba: &[[u8; 4]], width: u32, height: u32, uv: [f32; 2]) -> [f32; 4] {
    if rgba.is_empty() || width == 0 || height == 0 {
        return [0.0; 4];
    }
    let fx = (uv[0].clamp(0.0, 1.0) * width as f32 - 0.5).clamp(0.0, (width - 1) as f32);
    let fy = (uv[1].clamp(0.0, 1.0) * height as f32 - 0.5).clamp(0.0, (height - 1) as f32);
    let x0 = fx.floor() as u32;
    let y0 = fy.floor() as u32;
    let x1 = (x0 + 1).min(width - 1);
    let y1 = (y0 + 1).min(height - 1);
    let tx = fx - x0 as f32;
    let ty = fy - y0 as f32;
    let p = |x: u32, y: u32| -> [f32; 4] {
        let c = rgba[(y * width + x) as usize];
        [
            f32::from(c[0]) / 255.0,
            f32::from(c[1]) / 255.0,
            f32::from(c[2]) / 255.0,
            f32::from(c[3]) / 255.0,
        ]
    };
    let c00 = p(x0, y0);
    let c10 = p(x1, y0);
    let c01 = p(x0, y1);
    let c11 = p(x1, y1);
    let mut out = [0.0; 4];
    for i in 0..4 {
        let top = c00[i] + (c10[i] - c00[i]) * tx;
        let bot = c01[i] + (c11[i] - c01[i]) * tx;
        out[i] = top + (bot - top) * ty;
    }
    out
}

/// Sample coverage `(sharp_fill_alpha, true_signed_distance_norm)` from an MSDF/MTSDF buffer.
pub fn sample_msdf_coverage(
    rgba: &[[u8; 4]],
    width: u32,
    height: u32,
    uv: [f32; 2],
    px_range: f32,
    screen_px_per_texel: f32,
    mode: MsdfMode,
) -> (f32, f32) {
    let s = bilinear_rgba(rgba, width, height, uv);
    let sd_sharp = match mode {
        MsdfMode::Sdf => s[0] - 0.5,
        MsdfMode::Msdf | MsdfMode::Mtsdf => median3(s[0], s[1], s[2]) - 0.5,
    };
    let sd_true = match mode {
        MsdfMode::Mtsdf => s[3] - 0.5,
        MsdfMode::Sdf | MsdfMode::Msdf => sd_sharp,
    };
    let screen_px_dist = (px_range * screen_px_per_texel.max(0.25)).max(1.0) * sd_sharp;
    let alpha = (screen_px_dist + 0.5).clamp(0.0, 1.0);
    (alpha, sd_true)
}

/// Built-in sharp-cornered procedural MSDF/MTSDF vector icon shapes for testing and UI icons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProceduralMsdfIcon {
    PlayTriangle,
    SharpStar,
    ChevronRight,
    Hexagon,
}

fn edge_signed_dist(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let e = [b[0] - a[0], b[1] - a[1]];
    let w = [p[0] - a[0], p[1] - a[1]];
    let ee = (e[0] * e[0] + e[1] * e[1]).max(1e-8);
    let t = ((w[0] * e[0] + w[1] * e[1]) / ee).clamp(0.0, 1.0);
    let dx = w[0] - e[0] * t;
    let dy = w[1] - e[1] * t;
    let dist = (dx * dx + dy * dy).sqrt();
    let cross = e[0] * w[1] - e[1] * w[0];
    if cross >= 0.0 { dist } else { -dist }
}

/// Generate a deterministic procedural MTSDF `[R, G, B, A]` buffer with per-edge channels
/// preserving razor-sharp corners under arbitrary magnification.
pub fn generate_procedural_msdf_icon_rgba(
    icon: ProceduralMsdfIcon,
    size: u32,
    px_range: f32,
) -> Vec<[u8; 4]> {
    let dim = size.clamp(16, 512);
    let range = px_range.clamp(2.0, 24.0) / dim as f32;
    let verts: Vec<[f32; 2]> = match icon {
        ProceduralMsdfIcon::PlayTriangle => vec![[0.24, 0.16], [0.84, 0.50], [0.24, 0.84]],
        ProceduralMsdfIcon::ChevronRight => vec![
            [0.26, 0.14],
            [0.44, 0.14],
            [0.78, 0.50],
            [0.44, 0.86],
            [0.26, 0.86],
            [0.60, 0.50],
        ],
        ProceduralMsdfIcon::Hexagon => (0..6)
            .map(|i| {
                let a = (i as f32) * std::f32::consts::TAU / 6.0;
                [0.5 + 0.34 * a.cos(), 0.5 + 0.34 * a.sin()]
            })
            .collect(),
        ProceduralMsdfIcon::SharpStar => (0..10)
            .map(|i| {
                let a = (i as f32) * std::f32::consts::TAU / 10.0 - std::f32::consts::FRAC_PI_2;
                let r = if i % 2 == 0 { 0.38 } else { 0.16 };
                [0.5 + r * a.cos(), 0.5 + r * a.sin()]
            })
            .collect(),
    };

    let n = verts.len();
    let mut out = Vec::with_capacity((dim * dim) as usize);
    for y in 0..dim {
        let py = (y as f32 + 0.5) / dim as f32;
        for x in 0..dim {
            let px = (x as f32 + 0.5) / dim as f32;
            let p = [px, py];
            let mut ch_best = [f32::MAX; 3];
            let mut ch_signed = [0.0_f32; 3];
            let mut min_abs = f32::MAX;
            let mut min_signed = 0.0_f32;
            // Point-in-polygon parity for true SDF sign
            let mut inside = false;
            for i in 0..n {
                let a = verts[i];
                let b = verts[(i + 1) % n];
                if ((a[1] > py) != (b[1] > py))
                    && (px < (b[0] - a[0]) * (py - a[1]) / (b[1] - a[1] + 1e-8) + a[0])
                {
                    inside = !inside;
                }
                let sd = edge_signed_dist(p, a, b);
                let ad = sd.abs();
                if ad < min_abs {
                    min_abs = ad;
                    min_signed = sd;
                }
                let ch = i % 3;
                if ad < ch_best[ch] {
                    ch_best[ch] = ad;
                    ch_signed[ch] = sd;
                }
            }
            let true_sd = if inside { min_abs } else { -min_abs };
            let _ = min_signed;
            let encode =
                |d: f32| -> u8 { ((0.5 + d / range).clamp(0.0, 1.0) * 255.0).round() as u8 };
            // Preserve per-edge half-planes near sharp corners while clamping far-field channels
            // to true polygon sign so exterior regions never invert via two-edge half-plane overlap.
            let clamp_far = |sd: f32| -> f32 {
                if ((!inside && sd > 0.0) || (inside && sd < 0.0)) && min_abs > range * 0.35 {
                    true_sd
                } else {
                    sd
                }
            };
            let r = if ch_best[0] < f32::MAX * 0.5 {
                clamp_far(ch_signed[0])
            } else {
                true_sd
            };
            let g = if ch_best[1] < f32::MAX * 0.5 {
                clamp_far(ch_signed[1])
            } else {
                true_sd
            };
            let b = if ch_best[2] < f32::MAX * 0.5 {
                clamp_far(ch_signed[2])
            } else {
                true_sd
            };
            out.push([encode(r), encode(g), encode(b), encode(true_sd)]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn msdf_preserves_sharp_triangle_corners_and_atlas_validates() {
        let mut atlas = MsdfAtlasSpec {
            width: 64,
            height: 64,
            mode: MsdfMode::Mtsdf,
            px_range: 4.0,
            ..Default::default()
        };
        atlas.glyphs.insert(
            "play".into(),
            MsdfGlyphMetric {
                id: "play".into(),
                uv_bounds: [0.0, 0.0, 1.0, 1.0],
                px_range: 4.0,
                advance_px: 24.0,
            },
        );
        atlas.validate().unwrap();

        let rgba = generate_procedural_msdf_icon_rgba(ProceduralMsdfIcon::PlayTriangle, 32, 4.0);
        // Inside center of triangle
        let (inside_cov, inside_sd) =
            sample_msdf_coverage(&rgba, 32, 32, [0.42, 0.50], 4.0, 4.0, MsdfMode::Mtsdf);
        assert!(inside_cov > 0.95);
        assert!(inside_sd > 0.0);

        // Sharp tip near [0.81, 0.50] stays crisp under 4x upscaling
        let (tip_cov, _) =
            sample_msdf_coverage(&rgba, 32, 32, [0.80, 0.50], 4.0, 4.0, MsdfMode::Mtsdf);
        assert!(tip_cov > 0.5);

        // Outside corner
        let (out_cov, out_sd) =
            sample_msdf_coverage(&rgba, 32, 32, [0.95, 0.10], 4.0, 4.0, MsdfMode::Mtsdf);
        assert!(out_cov < 0.05);
        assert!(out_sd < 0.0);
    }
}
