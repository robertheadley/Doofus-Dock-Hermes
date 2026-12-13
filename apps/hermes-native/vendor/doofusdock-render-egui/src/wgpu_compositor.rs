//! Direct zero-readback `egui-wgpu` GPU surface and `EffectActionSpec` compositor.
//!
//! Renders multi-step `EffectActionSpec` surfaces (SDF bevel/emboss, gradients,
//! procedural brushed grain, inner/outer luminous glow, contour strokes, and
//! live audio/time uniforms) directly inside `egui_wgpu`'s active render pass
//! via `egui_wgpu::CallbackTrait`.

use crate::compiled_theme::contour::parse_hex_color;
use crate::effect_pipeline::{
    EffectStageTrace, MAX_EFFECT_SURFACE_DIM, evaluate_effect_action_with_trace,
};
use doofusdock_core::{
    ContourSpec, EffectActionSpec, EffectStep, LightKind, LightingEnvironment,
    ProceduralMaterialSpec, ProceduralShadowSpec, SdfGpuOpRecord, SdfLibrary, SdfNode,
    StudioEnvironmentPreset, generate_layered_shadows, parse_hex_rgb_f32,
    validate_reflection_dependencies,
};
use egui::{Color32, Rect};
use egui_wgpu::wgpu;
use std::collections::BTreeMap;
use std::num::NonZeroU64;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

/// 160-byte GPU uniform payload (10 × `vec4<f32>`) for `GPU_EFFECT_ACTION_WGSL`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GpuEffectUniforms {
    /// `[width_px, height_px, padding_px, dpi_scale]`
    pub rect_pad: [f32; 4],
    /// `[tl, tr, br, bl]`
    pub corner_radii: [f32; 4],
    /// Linear/sRGB top gradient color `[r, g, b, a]`
    pub color_top: [f32; 4],
    /// Linear/sRGB bottom gradient color `[r, g, b, a]`
    pub color_bottom: [f32; 4],
    /// Glow / bloom tint color `[r, g, b, a]`
    pub glow_color: [f32; 4],
    /// Contour stroke color `[r, g, b, a]`
    pub stroke_color: [f32; 4],
    /// `[light_angle_rad, bevel_depth_px, highlight_opacity, shadow_opacity]`
    pub bevel_params: [f32; 4],
    /// `[outer_glow_radius_px, inner_glow_radius_px, glow_intensity, stroke_width_px]`
    pub glow_params: [f32; 4],
    /// `[noise_intensity, noise_scale_px, noise_kind, inset_flag]`
    pub noise_params: [f32; 4],
    /// `[time_sec, audio_level, exposure, vignette]`
    pub live_params: [f32; 4],
}

impl Default for GpuEffectUniforms {
    fn default() -> Self {
        Self {
            rect_pad: [128.0, 48.0, 0.0, 1.0],
            corner_radii: [6.0; 4],
            color_top: [0.12, 0.14, 0.18, 1.0],
            color_bottom: [0.06, 0.07, 0.09, 1.0],
            glow_color: [0.96, 0.65, 0.18, 0.85],
            stroke_color: [0.28, 0.33, 0.42, 0.9],
            bevel_params: [115.0_f32.to_radians(), 1.5, 0.35, 0.65],
            glow_params: [0.0, 0.0, 1.0, 1.0],
            noise_params: [0.1, 4.0, 1.0, 0.0],
            live_params: [0.0, 0.0, 0.0, 0.0],
        }
    }
}

impl GpuEffectUniforms {
    /// Serialize into deterministic little-endian bytes for `queue.write_buffer`.
    pub fn to_bytes(&self) -> [u8; 160] {
        let mut out = [0u8; 160];
        let groups = [
            self.rect_pad,
            self.corner_radii,
            self.color_top,
            self.color_bottom,
            self.glow_color,
            self.stroke_color,
            self.bevel_params,
            self.glow_params,
            self.noise_params,
            self.live_params,
        ];
        for (g_idx, vec4) in groups.iter().enumerate() {
            for (c_idx, val) in vec4.iter().enumerate() {
                let off = (g_idx * 4 + c_idx) * 4;
                out[off..off + 4].copy_from_slice(&val.to_le_bytes());
            }
        }
        out
    }
}

/// Maximum pooled ping-pong render targets retained inside `GpuPingPongPool`.
pub const MAX_GPU_PING_PONG_TARGETS: usize = 8;

/// Dual-Kawase downsample + upsample WGSL shader for multi-pass GPU bloom and blur.
pub const GPU_KAWASE_PASS_WGSL: &str = r#"
struct KawasePassUniforms {
    texel_offset: vec4<f32>,
};

@group(0) @binding(0) var<uniform> k: KawasePassUniforms;
@group(0) @binding(1) var src_tex: texture_2d<f32>;
@group(0) @binding(2) var src_sampler: sampler;

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VertexOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let pos = positions[idx];
    var out: VertexOut;
    out.position = vec4<f32>(pos, 0.0, 1.0);
    out.uv = vec2<f32>(pos.x * 0.5 + 0.5, 0.5 - pos.y * 0.5);
    return out;
}

@fragment
fn fs_downsample(in: VertexOut) -> @location(0) vec4<f32> {
    let halfpixel = k.texel_offset.xy;
    var sum = textureSample(src_tex, src_sampler, in.uv) * 4.0;
    sum = sum + textureSample(src_tex, src_sampler, in.uv - halfpixel);
    sum = sum + textureSample(src_tex, src_sampler, in.uv + halfpixel);
    sum = sum + textureSample(src_tex, src_sampler, in.uv + vec2<f32>(halfpixel.x, -halfpixel.y));
    sum = sum + textureSample(src_tex, src_sampler, in.uv - vec2<f32>(halfpixel.x, -halfpixel.y));
    return sum / 8.0;
}

@fragment
fn fs_upsample(in: VertexOut) -> @location(0) vec4<f32> {
    let hp = k.texel_offset.xy;
    var sum = textureSample(src_tex, src_sampler, in.uv + vec2<f32>(-hp.x * 2.0, 0.0));
    sum = sum + textureSample(src_tex, src_sampler, in.uv + vec2<f32>(-hp.x, hp.y)) * 2.0;
    sum = sum + textureSample(src_tex, src_sampler, in.uv + vec2<f32>(0.0, hp.y * 2.0));
    sum = sum + textureSample(src_tex, src_sampler, in.uv + vec2<f32>(hp.x, hp.y)) * 2.0;
    sum = sum + textureSample(src_tex, src_sampler, in.uv + vec2<f32>(hp.x * 2.0, 0.0));
    sum = sum + textureSample(src_tex, src_sampler, in.uv + vec2<f32>(hp.x, -hp.y)) * 2.0;
    sum = sum + textureSample(src_tex, src_sampler, in.uv + vec2<f32>(0.0, -hp.y * 2.0));
    sum = sum + textureSample(src_tex, src_sampler, in.uv + vec2<f32>(-hp.x, -hp.y)) * 2.0;
    return (sum / 12.0) * k.texel_offset.z;
}
"#;

/// Live scene backdrop frosted blur & saturation/tint grading WGSL pass.
pub const GPU_BACKDROP_COMPOSITE_WGSL: &str = r#"
struct BackdropUniforms {
    texel_and_grade: vec4<f32>,
    tint_rgba: vec4<f32>,
};

@group(0) @binding(0) var<uniform> b: BackdropUniforms;
@group(0) @binding(1) var backdrop_tex: texture_2d<f32>;
@group(0) @binding(2) var backdrop_sampler: sampler;

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VertexOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let pos = positions[idx];
    var out: VertexOut;
    out.position = vec4<f32>(pos, 0.0, 1.0);
    out.uv = vec2<f32>(pos.x * 0.5 + 0.5, 0.5 - pos.y * 0.5);
    return out;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let step_uv = b.texel_and_grade.xy * max(b.texel_and_grade.z, 1.0);
    var acc = textureSample(backdrop_tex, backdrop_sampler, in.uv) * 0.4;
    acc = acc + textureSample(backdrop_tex, backdrop_sampler, in.uv + vec2<f32>(step_uv.x, 0.0)) * 0.15;
    acc = acc + textureSample(backdrop_tex, backdrop_sampler, in.uv - vec2<f32>(step_uv.x, 0.0)) * 0.15;
    acc = acc + textureSample(backdrop_tex, backdrop_sampler, in.uv + vec2<f32>(0.0, step_uv.y)) * 0.15;
    acc = acc + textureSample(backdrop_tex, backdrop_sampler, in.uv - vec2<f32>(0.0, step_uv.y)) * 0.15;
    let luma = dot(acc.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let sat = mix(vec3<f32>(luma), acc.rgb, b.texel_and_grade.w);
    let tinted = mix(sat, b.tint_rgba.rgb, clamp(b.tint_rgba.a, 0.0, 1.0));
    return vec4<f32>(tinted, 1.0);
}
"#;

/// Pass role scheduled inside [`GpuPingPongPassPlan`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GpuEffectPassKind {
    BaseSurface,
    BackdropSampleBlur,
    KawaseDownsample { level: u32 },
    KawaseUpsample { level: u32 },
    FinalComposite,
}

/// One deterministic GPU render pass using pooled texture slots.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GpuPlannedPass {
    pub pass_index: usize,
    pub kind: GpuEffectPassKind,
    pub target_slot: usize,
    pub source_slot: Option<usize>,
    pub width: u32,
    pub height: u32,
    pub step_indices: Vec<usize>,
}

/// Deterministic GPU ping-pong + backdrop execution schedule for an `EffectActionSpec`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GpuPingPongPassPlan {
    pub action_id: String,
    pub base_width: u32,
    pub base_height: u32,
    pub max_live_textures: usize,
    pub uses_scene_backdrop: bool,
    pub passes: Vec<GpuPlannedPass>,
}

/// Plan pooled ping-pong passes and optional scene backdrop capture for `action`.
pub fn plan_gpu_effect_passes(
    action: &EffectActionSpec,
    width: u32,
    height: u32,
    has_scene_backdrop: bool,
) -> Result<GpuPingPongPassPlan, String> {
    action.validate()?;
    let w = width.clamp(1, MAX_EFFECT_SURFACE_DIM);
    let h = height.clamp(1, MAX_EFFECT_SURFACE_DIM);

    let mut backdrop_steps = Vec::new();
    let mut bloom_steps = Vec::new();
    let mut base_steps = Vec::new();
    let mut bloom_iterations = 0u32;

    for (idx, step) in action.steps.iter().enumerate() {
        match step {
            EffectStep::BackdropBlur { .. } | EffectStep::OpticalRefraction { .. } => {
                backdrop_steps.push(idx)
            }
            EffectStep::DualKawaseBloom { passes, .. } => {
                bloom_steps.push(idx);
                bloom_iterations = bloom_iterations.max(u32::from(*passes).clamp(1, 3));
            }
            EffectStep::OuterGlow { .. } => {
                bloom_steps.push(idx);
                bloom_iterations = bloom_iterations.max(2);
            }
            _ => base_steps.push(idx),
        }
    }

    let uses_scene_backdrop = has_scene_backdrop && !backdrop_steps.is_empty();
    let mut passes = Vec::new();
    let mut next_idx = 0usize;
    let mut current_slot = 0usize;

    if uses_scene_backdrop {
        passes.push(GpuPlannedPass {
            pass_index: next_idx,
            kind: GpuEffectPassKind::BackdropSampleBlur,
            target_slot: 0,
            source_slot: Some(2),
            width: w,
            height: h,
            step_indices: backdrop_steps,
        });
        next_idx += 1;
    }

    passes.push(GpuPlannedPass {
        pass_index: next_idx,
        kind: GpuEffectPassKind::BaseSurface,
        target_slot: current_slot,
        source_slot: uses_scene_backdrop.then_some(0),
        width: w,
        height: h,
        step_indices: base_steps,
    });
    next_idx += 1;

    if bloom_iterations > 0 {
        for lvl in 1..=bloom_iterations {
            let divisor = 1u32 << lvl;
            let dst = 1 - current_slot;
            passes.push(GpuPlannedPass {
                pass_index: next_idx,
                kind: GpuEffectPassKind::KawaseDownsample { level: lvl },
                target_slot: dst,
                source_slot: Some(current_slot),
                width: (w / divisor).max(1),
                height: (h / divisor).max(1),
                step_indices: bloom_steps.clone(),
            });
            current_slot = dst;
            next_idx += 1;
        }
        for lvl in (1..=bloom_iterations).rev() {
            let divisor = 1u32 << (lvl - 1);
            let dst = 1 - current_slot;
            passes.push(GpuPlannedPass {
                pass_index: next_idx,
                kind: GpuEffectPassKind::KawaseUpsample { level: lvl },
                target_slot: dst,
                source_slot: Some(current_slot),
                width: (w / divisor).max(1),
                height: (h / divisor).max(1),
                step_indices: bloom_steps.clone(),
            });
            current_slot = dst;
            next_idx += 1;
        }
    }

    passes.push(GpuPlannedPass {
        pass_index: next_idx,
        kind: GpuEffectPassKind::FinalComposite,
        target_slot: 0,
        source_slot: Some(current_slot),
        width: w,
        height: h,
        step_indices: (0..action.steps.len()).collect(),
    });

    let max_slot = passes
        .iter()
        .flat_map(|p| std::iter::once(p.target_slot).chain(p.source_slot))
        .max()
        .unwrap_or(0);

    Ok(GpuPingPongPassPlan {
        action_id: action.id.clone(),
        base_width: w,
        base_height: h,
        max_live_textures: max_slot + 1,
        uses_scene_backdrop,
        passes,
    })
}

/// Evaluate CPU `EffectStageTrace` alongside the GPU `GpuPingPongPassPlan` (`VR-02`).
pub fn build_gpu_effect_stage_trace(
    action: &EffectActionSpec,
    contour: &ContourSpec,
    rect: Rect,
    params: &BTreeMap<String, f32>,
    backdrop: Option<(&[Color32], u32, u32)>,
    capture_images: bool,
) -> Result<(GpuPingPongPassPlan, EffectStageTrace), String> {
    let (_output, trace) =
        evaluate_effect_action_with_trace(action, contour, rect, params, backdrop, capture_images)?;
    let plan = plan_gpu_effect_passes(action, trace.width, trace.height, backdrop.is_some())?;
    Ok((plan, trace))
}

/// Pooled offscreen GPU render target retained across frames without per-frame allocation.
pub struct PooledRenderTarget {
    pub width: u32,
    pub height: u32,
    pub format: wgpu::TextureFormat,
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
}

/// Bounded pool of reusable GPU textures for Dual-Kawase ping-pong passes.
#[derive(Default)]
pub struct GpuPingPongPool {
    targets: Vec<PooledRenderTarget>,
}

impl GpuPingPongPool {
    pub fn len(&self) -> usize {
        self.targets.len()
    }

    pub fn is_empty(&self) -> bool {
        self.targets.is_empty()
    }

    pub fn view(&self, index: usize) -> Option<&wgpu::TextureView> {
        self.targets.get(index).map(|t| &t.view)
    }

    pub fn clear(&mut self) {
        self.targets.clear();
    }

    /// Reuse an existing slot matching dimensions/format, or create one up to `MAX_GPU_PING_PONG_TARGETS`.
    pub fn acquire_or_create(
        &mut self,
        device: &wgpu::Device,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
    ) -> usize {
        let w = width.clamp(1, MAX_EFFECT_SURFACE_DIM);
        let h = height.clamp(1, MAX_EFFECT_SURFACE_DIM);
        if let Some(pos) = self
            .targets
            .iter()
            .position(|t| t.width == w && t.height == h && t.format == format)
        {
            return pos;
        }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("DoofusDock GPU ping-pong target"),
            size: wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        let entry = PooledRenderTarget {
            width: w,
            height: h,
            format,
            texture,
            view,
        };
        if self.targets.len() >= MAX_GPU_PING_PONG_TARGETS {
            self.targets[0] = entry;
            0
        } else {
            self.targets.push(entry);
            self.targets.len() - 1
        }
    }
}

/// Zero-readback GPU scene backdrop capture target updated via `copy_texture_to_texture`.
#[derive(Default)]
pub struct SceneBackdropCapture {
    target: Option<PooledRenderTarget>,
}

impl SceneBackdropCapture {
    /// Copy a screen region into a reusable GPU backdrop texture without CPU readback.
    #[allow(clippy::too_many_arguments)]
    pub fn ensure_and_copy(
        &mut self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        src_texture: &wgpu::Texture,
        origin: [u32; 2],
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
    ) -> &wgpu::TextureView {
        let w = width.clamp(1, MAX_EFFECT_SURFACE_DIM);
        let h = height.clamp(1, MAX_EFFECT_SURFACE_DIM);
        let needs_alloc = self
            .target
            .as_ref()
            .is_none_or(|t| t.width != w || t.height != h || t.format != format);
        if needs_alloc {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("DoofusDock GPU scene backdrop capture"),
                size: wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            self.target = Some(PooledRenderTarget {
                width: w,
                height: h,
                format,
                texture,
                view,
            });
        }
        let target = self.target.as_ref().expect("backdrop target allocated");
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture: src_texture,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: origin[0],
                    y: origin[1],
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture: &target.texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        &target.view
    }
}

/// WGSL vertex + fragment shader executing an `EffectActionSpec` directly on GPU.
pub const GPU_EFFECT_ACTION_WGSL: &str = r#"
struct GpuEffectUniforms {
    rect_pad: vec4<f32>,
    corner_radii: vec4<f32>,
    color_top: vec4<f32>,
    color_bottom: vec4<f32>,
    glow_color: vec4<f32>,
    stroke_color: vec4<f32>,
    bevel_params: vec4<f32>,
    glow_params: vec4<f32>,
    noise_params: vec4<f32>,
    live_params: vec4<f32>,
};

@group(0) @binding(0) var<uniform> u: GpuEffectUniforms;

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VertexOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let pos = positions[idx];
    var out: VertexOut;
    out.position = vec4<f32>(pos, 0.0, 1.0);
    out.uv = vec2<f32>(pos.x * 0.5 + 0.5, 0.5 - pos.y * 0.5);
    return out;
}

fn sd_rounded_box(p: vec2<f32>, b: vec2<f32>, r: vec4<f32>) -> f32 {
    var rx = select(r.w, r.z, p.x >= 0.0);
    if p.y < 0.0 {
        rx = select(r.x, r.y, p.x >= 0.0);
    }
    let rad = min(rx, min(b.x, b.y));
    let q = abs(p) - b + vec2<f32>(rad);
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0))) - rad;
}

fn hash21(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(123.34, 456.21));
    let d = dot(q, q + vec2<f32>(45.32));
    return fract((q.x + q.y) * d);
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let w = max(u.rect_pad.x, 1.0);
    let h = max(u.rect_pad.y, 1.0);
    let pad = max(u.rect_pad.z, 0.0);
    let total = vec2<f32>(w + pad * 2.0, h + pad * 2.0);
    let local_px = in.uv * total - vec2<f32>(pad, pad);
    let half_ext = vec2<f32>(w * 0.5, h * 0.5);
    let p = local_px - half_ext;

    let d = sd_rounded_box(p, half_ext, u.corner_radii);
    let cov = smoothstep(0.65, -0.65, d);

    let grad_t = clamp(local_px.y / h, 0.0, 1.0);
    var base = mix(u.color_top, u.color_bottom, grad_t);

    // Procedural surface texture (1=brushed_metal, 2=fine_grain, 3=scanlines)
    let noise_int = u.noise_params.x;
    let noise_scale = max(u.noise_params.y, 1.0);
    let noise_kind = u.noise_params.z;
    if noise_int > 0.001 && cov > 0.001 {
        var n = 0.0;
        if noise_kind < 1.5 {
            n = hash21(vec2<f32>(floor(local_px.x / noise_scale), floor(local_px.y))) - 0.5;
        } else if noise_kind < 2.5 {
            n = hash21(floor(local_px / noise_scale)) - 0.5;
        } else {
            let line = u32(floor(local_px.y / noise_scale)) & 1u;
            n = select(0.25, -0.25, line == 1u);
        }
        base = vec4<f32>(clamp(base.rgb + vec3<f32>(n * noise_int), vec3<f32>(0.0), vec3<f32>(1.0)), base.a);
    }

    // Analytic SDF directional Bevel & Emboss
    let depth = u.bevel_params.y;
    if depth > 0.05 && cov > 0.001 && -d < depth + 1.0 {
        let eps = 0.75;
        let gx = sd_rounded_box(p + vec2<f32>(eps, 0.0), half_ext, u.corner_radii)
               - sd_rounded_box(p - vec2<f32>(eps, 0.0), half_ext, u.corner_radii);
        let gy = sd_rounded_box(p + vec2<f32>(0.0, eps), half_ext, u.corner_radii)
               - sd_rounded_box(p - vec2<f32>(0.0, eps), half_ext, u.corner_radii);
        let nrm = normalize(vec2<f32>(gx, gy) + vec2<f32>(1e-5, 0.0));
        let inv = select(1.0, -1.0, u.noise_params.w > 0.5);
        let light_dir = vec2<f32>(-cos(u.bevel_params.x), -sin(u.bevel_params.x));
        let ldot = dot(nrm * inv, light_dir);
        let rim = clamp(1.0 - max(-d, 0.0) / depth, 0.0, 1.0);
        if ldot > 0.0 {
            base = vec4<f32>(
                mix(base.rgb, vec3<f32>(1.0), ldot * rim * u.bevel_params.z),
                base.a
            );
        } else {
            base = vec4<f32>(
                base.rgb * (1.0 - (-ldot) * rim * u.bevel_params.w),
                base.a
            );
        }
    }

    // Inner glow
    let inner_r = u.glow_params.y;
    let audio_boost = 1.0 + clamp(u.live_params.y, 0.0, 2.0) * 0.45;
    let glow_int = u.glow_params.z * audio_boost;
    if inner_r > 0.1 && cov > 0.001 && -d < inner_r {
        let f = pow(clamp((inner_r - max(-d, 0.0)) / inner_r, 0.0, 1.0), 1.6);
        base = vec4<f32>(
            clamp(base.rgb + u.glow_color.rgb * (f * 0.45 * glow_int), vec3<f32>(0.0), vec3<f32>(1.0)),
            base.a
        );
    }

    // Contour stroke
    let stroke_w = u.glow_params.w;
    if stroke_w > 0.05 {
        let ring = abs(d + 0.5) - stroke_w * 0.5;
        let scov = smoothstep(0.65, -0.65, ring) * u.stroke_color.a;
        base = vec4<f32>(mix(base.rgb, u.stroke_color.rgb, scov), max(base.a, scov));
    }

    // Exposure & vignette
    let exp_mult = pow(2.0, clamp(u.live_params.z, -4.0, 4.0));
    base = vec4<f32>(clamp(base.rgb * exp_mult, vec3<f32>(0.0), vec3<f32>(1.0)), base.a);
    if u.live_params.w > 0.001 {
        let rn = length(p / max(half_ext, vec2<f32>(1.0)));
        let vig = clamp(1.0 - u.live_params.w * rn * rn * 0.5, 0.0, 1.0);
        base = vec4<f32>(base.rgb * vig, base.a);
    }

    // Outer additive glow halo
    let outer_r = u.glow_params.x;
    var outer_rgb = vec3<f32>(0.0);
    if outer_r > 0.1 && d > 0.0 && d < outer_r {
        let falloff = pow(clamp((outer_r - d) / outer_r, 0.0, 1.0), 1.85);
        outer_rgb = u.glow_color.rgb * (falloff * u.glow_color.a * glow_int);
    }

    let eff_a = base.a * cov;
    let out_rgb = clamp(base.rgb * eff_a + outer_rgb, vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(out_rgb, eff_a);
}
"#;

fn hex_to_vec4(hex: &str, opacity: f32) -> [f32; 4] {
    let c = parse_hex_color(hex, 1.0).unwrap_or(Color32::TRANSPARENT);
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    [
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
        (f32::from(a) / 255.0) * opacity.clamp(0.0, 1.0),
    ]
}

/// Lower a toolkit-independent `EffectActionSpec` + `ContourSpec` into GPU shader uniforms.
pub fn lower_effect_action_to_gpu_uniforms(
    action: &EffectActionSpec,
    contour: &ContourSpec,
    rect: Rect,
    params: &BTreeMap<String, f32>,
    time_sec: f32,
    audio_level: f32,
) -> GpuEffectUniforms {
    let corner_radii = match contour {
        ContourSpec::Rect { corner_radii_px } => *corner_radii_px,
        ContourSpec::ChamferedRect { chamfers_px } => *chamfers_px,
        ContourSpec::Ellipse => [rect.width().min(rect.height()) * 0.5; 4],
        ContourSpec::Polygon { .. } | ContourSpec::VectorPath { .. } | ContourSpec::Sdf { .. } => {
            [0.0; 4]
        }
    };

    let mut u = GpuEffectUniforms {
        rect_pad: [
            rect.width().max(1.0),
            rect.height().max(1.0),
            action.outer_padding_px(),
            1.0,
        ],
        corner_radii,
        glow_params: [0.0, 0.0, 1.0, 0.0],
        noise_params: [0.0, 2.0, 0.0, 0.0],
        live_params: [time_sec, audio_level, 0.0, 0.0],
        ..Default::default()
    };

    for step in &action.steps {
        match step {
            EffectStep::FillLinearGradient { stops, opacity, .. }
            | EffectStep::FillRadialGradient { stops, opacity, .. }
            | EffectStep::FillConicGradient { stops, opacity, .. } => {
                if let Some((_, first_hex)) = stops.first() {
                    u.color_top = hex_to_vec4(first_hex, *opacity);
                }
                if let Some((_, last_hex)) = stops.last() {
                    u.color_bottom = hex_to_vec4(last_hex, *opacity);
                }
            }
            EffectStep::ProceduralNoise {
                pattern,
                scale_px,
                intensity,
                ..
            } => {
                u.noise_params[0] = *intensity;
                u.noise_params[1] = *scale_px;
                u.noise_params[2] = match pattern.as_str() {
                    "brushed_metal" => 1.0,
                    "fine_grain" => 2.0,
                    "scanlines" => 3.0,
                    _ => 1.0,
                };
            }
            EffectStep::BevelEmboss {
                light_angle_deg,
                depth_px,
                highlight_opacity,
                shadow_opacity,
                inset,
                ..
            } => {
                u.bevel_params = [
                    light_angle_deg.to_radians(),
                    *depth_px,
                    *highlight_opacity,
                    *shadow_opacity,
                ];
                if *inset {
                    u.noise_params[3] = 1.0;
                }
            }
            EffectStep::InnerGlow {
                color,
                radius_px,
                opacity,
                ..
            } => {
                u.glow_color = hex_to_vec4(color, *opacity);
                u.glow_params[1] = *radius_px;
            }
            EffectStep::OuterGlow {
                color,
                radius_px,
                intensity,
                opacity,
                ..
            } => {
                u.glow_color = hex_to_vec4(color, *opacity);
                u.glow_params[0] = u.glow_params[0].max(*radius_px);
                u.glow_params[2] = *intensity;
            }
            EffectStep::DualKawaseBloom {
                radius_px,
                intensity,
                tint,
                ..
            } => {
                u.glow_params[0] = u.glow_params[0].max(*radius_px);
                u.glow_params[2] = u.glow_params[2].max(*intensity);
                if let Some(hex) = tint {
                    u.glow_color = hex_to_vec4(hex, 0.9);
                }
            }
            EffectStep::ContourStroke {
                color,
                width_px,
                opacity,
                ..
            } => {
                u.stroke_color = hex_to_vec4(color, *opacity);
                u.glow_params[3] = *width_px;
            }
            EffectStep::ColorGrade {
                exposure, vignette, ..
            } => {
                u.live_params[2] = *exposure;
                u.live_params[3] = *vignette;
            }
            EffectStep::DropShadow { .. }
            | EffectStep::BackdropBlur { .. }
            | EffectStep::OpticalRefraction { .. }
            | EffectStep::MaskLayer { .. } => {}
        }
    }

    if let Some(&glow) = params.get("glow_intensity")
        && glow.is_finite()
    {
        u.glow_params[2] = glow.clamp(0.0, 8.0);
    }
    if let Some(&angle) = params.get("light_angle_deg")
        && angle.is_finite()
    {
        u.bevel_params[0] = angle.to_radians();
    }
    if let Some(&exp) = params.get("exposure")
        && exp.is_finite()
    {
        u.live_params[2] = exp.clamp(-4.0, 4.0);
    }
    u
}

/// Maximum dynamic uniform draws pooled per frame without uniform overwrite contention.
pub const MAX_DYNAMIC_DRAWS_PER_FRAME: usize = 128;

/// Maximum permitted pixel count per app-owned live reflection surface (`1024x1024`).
pub const MAX_LIVE_REFLECTION_PIXELS: usize = 1024 * 1024;

/// Controlled registry of application-owned live reflection surfaces with cycle validation.
#[derive(Clone, Debug, Default)]
pub struct LiveReflectionRegistry {
    surfaces: BTreeMap<String, (u32, u32, Vec<Color32>)>,
    dependencies: BTreeMap<String, String>,
}

impl LiveReflectionRegistry {
    pub fn register_surface(
        &mut self,
        surface_id: impl Into<String>,
        width: u32,
        height: u32,
        pixels: Vec<Color32>,
    ) -> Result<(), String> {
        let id = surface_id.into();
        if id.trim().is_empty() || id.len() > 128 {
            return Err("LiveReflectionRegistry surface_id must be 1..=128 chars".into());
        }
        let expected = (width as usize).saturating_mul(height as usize);
        if width == 0 || height == 0 || expected > MAX_LIVE_REFLECTION_PIXELS {
            return Err("LiveReflectionRegistry surface exceeds MAX_LIVE_REFLECTION_PIXELS".into());
        }
        if pixels.len() != expected {
            return Err("LiveReflectionRegistry pixel buffer length mismatch".into());
        }
        self.surfaces.insert(id, (width, height, pixels));
        Ok(())
    }

    pub fn bind_reflection(
        &mut self,
        consumer_surface_id: impl Into<String>,
        source_surface_id: impl Into<String>,
    ) -> Result<(), String> {
        let consumer = consumer_surface_id.into();
        let source = source_surface_id.into();
        let mut candidate = self.dependencies.clone();
        candidate.insert(consumer.clone(), source.clone());
        validate_reflection_dependencies(&candidate)?;
        self.dependencies = candidate;
        Ok(())
    }

    pub fn get_surface(&self, id: &str) -> Option<(u32, u32, &[Color32])> {
        self.surfaces
            .get(id)
            .map(|(w, h, px)| (*w, *h, px.as_slice()))
    }

    pub fn registered_ids(&self) -> Vec<String> {
        self.surfaces.keys().cloned().collect()
    }

    pub fn clear(&mut self) {
        self.surfaces.clear();
        self.dependencies.clear();
    }
}

struct WgpuEffectPipelineState {
    pipeline: wgpu::RenderPipeline,
    kawase_downsample_pipeline: wgpu::RenderPipeline,
    kawase_upsample_pipeline: wgpu::RenderPipeline,
    backdrop_pipeline: wgpu::RenderPipeline,
    bind_group_layout: wgpu::BindGroupLayout,
    effect_slab_buffer: wgpu::Buffer,
    effect_bind_group: wgpu::BindGroup,
    effect_stride: u32,
    effect_cursor: AtomicUsize,
    sdf_pipeline: wgpu::RenderPipeline,
    sdf_slab_buffer: wgpu::Buffer,
    sdf_bind_group: wgpu::BindGroup,
    sdf_stride: u32,
    sdf_cursor: AtomicUsize,
    optical_pipeline: wgpu::RenderPipeline,
    optical_slab_buffer: wgpu::Buffer,
    optical_bind_group: wgpu::BindGroup,
    optical_stride: u32,
    optical_cursor: AtomicUsize,
    msdf_pipeline: wgpu::RenderPipeline,
    ping_pong_pool: GpuPingPongPool,
    scene_backdrop: SceneBackdropCapture,
}

/// Maximum postfix instructions evaluated per SDF surface on GPU (`64 * 48B + 448B = 3520B` uniform).
pub const MAX_GPU_SDF_OPS: usize = 64;
/// Maximum simultaneous GPU lights evaluated per SDF PBR draw.
pub const MAX_GPU_LIGHTS: usize = 4;

/// 48-byte GPU light record matching WGSL `GpuLightRecord`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GpuLightRecord {
    /// Directional: `[lx, ly, lz, intensity]`; Point/Spot/Area: `[pos_x_norm, pos_y_norm, distance_px, intensity]`
    pub dir_or_pos: [f32; 4],
    /// `[r, g, b, kind_id]` (`0=Dir, 1=Point, 2=Spot, 3=Area`)
    pub color_kind: [f32; 4],
    /// `[attenuation_radius_px, falloff_exp, spot_inner_cos, spot_outer_cos]`
    pub cone_atten: [f32; 4],
}

/// GPU SDF + Cook–Torrance PBR + Studio Environment + 4-Light + Beautiful Shadows WGSL pipeline.
pub const GPU_SDF_SURFACE_WGSL: &str = r#"
struct SdfGpuOp {
    kind: u32,
    flags: u32,
    extra: u32,
    pad: u32,
    p0: vec4<f32>,
    p1: vec4<f32>,
};

struct GpuLightRecord {
    dir_or_pos: vec4<f32>,
    color_kind: vec4<f32>,
    cone_atten: vec4<f32>,
};

struct SdfGpuUniforms {
    rect_meta: vec4<f32>,         // [width_px, height_px, span_x_px, span_y_px]
    op_meta: vec4<f32>,           // [op_count, dpi_scale, recessed_flag, shading_tier]
    base_color: vec4<f32>,        // [r, g, b, opacity]
    secondary_color: vec4<f32>,   // [r, g, b, ior]
    emission_color: vec4<f32>,    // [r, g, b, emission_strength]
    pbr_params: vec4<f32>,        // [roughness, metallic, specular_strength, reflectivity]
    bevel_grain: vec4<f32>,       // [bevel_width_px, bevel_depth_px, grain_intensity, grain_scale_px]
    aniso_params: vec4<f32>,      // [anisotropy, aniso_angle_rad, ambient_intensity, shadow_layers]
    sheen_params: vec4<f32>,      // [sheen_r, sheen_g, sheen_b, sheen_intensity]
    coat_irid_params: vec4<f32>,  // [sheen_roughness, clearcoat, clearcoat_roughness, iridescence]
    film_opt_params: vec4<f32>,   // [thin_film_nm, transmission, subsurface_strength, env_preset]
    tex_height_params: vec4<f32>, // [tex_kind, tex_scale_px, height_kind, height_strength]
    env_params: vec4<f32>,        // [env_rot_rad, env_intensity, env_exposure, light_count]
    ambient_color: vec4<f32>,     // [ar, ag, ab, ao]
    shadow_offset: vec4<f32>,     // [max_dx, max_dy, blur_px, opacity]
    shadow_color: vec4<f32>,      // [sr, sg, sb, spread_px]
    lights: array<GpuLightRecord, 4>,
    ops: array<SdfGpuOp, 64>,
};

@group(0) @binding(0) var<uniform> u: SdfGpuUniforms;

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VertexOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let pos = positions[idx];
    var out: VertexOut;
    out.position = vec4<f32>(pos, 0.0, 1.0);
    out.uv = vec2<f32>(pos.x * 0.5 + 0.5, 0.5 - pos.y * 0.5);
    return out;
}

fn rot2(p: vec2<f32>, rad: f32) -> vec2<f32> {
    let s = sin(rad);
    let c = cos(rad);
    return vec2<f32>(p.x * c - p.y * s, p.x * s + p.y * c);
}

fn gpu_sd_capsule(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>, r: f32) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let denom = max(dot(ba, ba), 1e-6);
    let h = clamp(dot(pa, ba) / denom, 0.0, 1.0);
    return length(pa - ba * h) - r;
}

fn gpu_sd_rounded_box(p: vec2<f32>, b: vec2<f32>, radii: vec4<f32>) -> f32 {
    var r = radii.x;
    if p.x > 0.0 {
        r = select(radii.y, radii.z, p.y > 0.0);
    } else if p.y > 0.0 {
        r = radii.w;
    }
    let rc = clamp(r, 0.0, min(b.x, b.y));
    let q = abs(p) - b + vec2<f32>(rc);
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0))) - rc;
}

fn gpu_sd_star(p: vec2<f32>, outer_r: f32, inner_r: f32, pts: u32) -> f32 {
    let n = f32(max(pts, 3u));
    let an = 3.14159265 / n;
    let ang = atan2(p.y, p.x) + 1.5707963;
    let m = ang - 2.0 * an * floor(ang / (2.0 * an));
    let sec = abs(m - an);
    let r = length(p);
    let q = vec2<f32>(r * cos(sec), r * sin(sec));
    let a = vec2<f32>(outer_r, 0.0);
    let b = vec2<f32>(inner_r * cos(an), inner_r * sin(an));
    let e = b - a;
    let w = q - a;
    let h = clamp(dot(w, e) / max(dot(e, e), 1e-6), 0.0, 1.0);
    let d = length(w - e * h);
    let cross_v = e.x * w.y - e.y * w.x;
    return select(-d, d, cross_v < 0.0);
}

fn eval_sdf_bytecode(pos: vec2<f32>) -> f32 {
    var d_stack: array<f32, 24>;
    var d_top: u32 = 0u;
    var p_stack: array<vec2<f32>, 12>;
    var p_top: u32 = 1u;
    p_stack[0] = pos;

    let op_cnt = min(u32(u.op_meta.x), 64u);
    for (var i: u32 = 0u; i < op_cnt; i = i + 1u) {
        let op = u.ops[i];
        let p = p_stack[p_top - 1u];
        let k = op.kind;
        if k == 1u {
            d_stack[d_top] = length(p) - op.p0.x;
            d_top = min(d_top + 1u, 23u);
        } else if k == 2u {
            let ab = max(op.p0.xy, vec2<f32>(1e-4));
            let k0 = length(p / ab);
            let k1 = length(p / (ab * ab));
            d_stack[d_top] = k0 * (k0 - 1.0) / max(k1, 1e-5);
            d_top = min(d_top + 1u, 23u);
        } else if k == 3u {
            let q = abs(p) - op.p0.xy;
            d_stack[d_top] = min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0)));
            d_top = min(d_top + 1u, 23u);
        } else if k == 4u {
            d_stack[d_top] = gpu_sd_rounded_box(p, op.p0.xy, vec4<f32>(op.p0.z));
            d_top = min(d_top + 1u, 23u);
        } else if k == 5u {
            d_stack[d_top] = gpu_sd_rounded_box(p, op.p0.xy, op.p1);
            d_top = min(d_top + 1u, 23u);
        } else if k == 6u {
            let bx = max(op.p0.x, 1e-4);
            let by = max(op.p0.y, 1e-4);
            let ax = abs(p.x) / bx;
            let ay = abs(p.y) / by;
            let ex = max(op.p0.z, 2.0);
            let lp = pow(pow(ax, ex) + pow(ay, ex), 1.0 / ex);
            var ng = min(bx, by);
            if lp > 1e-5 {
                let gx = pow(ax / lp, max(ex - 1.0, 1.0)) / bx;
                let gy = pow(ay / lp, max(ex - 1.0, 1.0)) / by;
                ng = 1.0 / max(length(vec2<f32>(gx, gy)), 1e-6);
            }
            d_stack[d_top] = (lp - 1.0) * ng;
            d_top = min(d_top + 1u, 23u);
        } else if k == 7u {
            d_stack[d_top] = gpu_sd_capsule(p, op.p0.xy, op.p0.zw, op.p1.x);
            d_top = min(d_top + 1u, 23u);
        } else if k == 10u {
            d_stack[d_top] = gpu_sd_capsule(p, op.p0.xy, op.p0.zw, op.p1.x * 0.5);
            d_top = min(d_top + 1u, 23u);
        } else if k == 11u {
            d_stack[d_top] = abs(length(p) - op.p0.x) - op.p0.y * 0.5;
            d_top = min(d_top + 1u, 23u);
        } else if k == 14u {
            d_stack[d_top] = gpu_sd_star(p, op.p0.x, op.p0.y, op.extra);
            d_top = min(d_top + 1u, 23u);
        } else if k == 9u {
            let n = f32(max(op.extra, 3u));
            let an = 3.14159265 / n;
            let ang = atan2(p.x, p.y);
            let m = ang - 2.0 * an * floor(ang / (2.0 * an)) - an;
            let r = length(p);
            let lx = r * cos(m) - op.p0.x * cos(an);
            let ly = abs(r * sin(m)) - op.p0.x * sin(an);
            d_stack[d_top] = min(max(lx, ly), 0.0) + length(max(vec2<f32>(lx, ly), vec2<f32>(0.0)));
            d_top = min(d_top + 1u, 23u);
        } else if k >= 32u && k <= 38u && d_top >= 2u {
            let b = d_stack[d_top - 1u];
            let a = d_stack[d_top - 2u];
            var res = min(a, b);
            if k == 33u {
                res = max(a, b);
            } else if k == 34u {
                res = max(a, -b);
            } else if k == 35u {
                res = max(min(a, b), -max(a, b));
            } else if k == 36u {
                let kk = max(op.p0.x, 1e-4);
                let h = clamp(0.5 + 0.5 * (b - a) / kk, 0.0, 1.0);
                res = mix(b, a, h) - kk * h * (1.0 - h);
            } else if k == 37u {
                let kk = max(op.p0.x, 1e-4);
                let h = clamp(0.5 - 0.5 * (b - a) / kk, 0.0, 1.0);
                res = mix(b, a, h) + kk * h * (1.0 - h);
            } else if k == 38u {
                let kk = max(op.p0.x, 1e-4);
                let h = clamp(0.5 - 0.5 * (a + b) / kk, 0.0, 1.0);
                res = mix(a, -b, h) + kk * h * (1.0 - h);
            }
            d_stack[d_top - 2u] = res;
            d_top = d_top - 1u;
        } else if k == 39u && d_top >= 1u {
            d_stack[d_top - 1u] = abs(d_stack[d_top - 1u]) - op.p0.x * 0.5;
        } else if k == 40u && d_top >= 1u {
            d_stack[d_top - 1u] = d_stack[d_top - 1u] - op.p0.x;
        } else if k == 41u && d_top >= 1u {
            d_stack[d_top - 1u] = d_stack[d_top - 1u]
                + sin(op.p0.x * p.x + op.p0.w) * cos(op.p0.y * p.y + op.p0.w) * op.p0.z;
        } else if k == 48u && p_top < 12u {
            let sc = max(op.p0.w, 1e-4);
            let shifted = p - op.p0.xy;
            let rotated = rot2(shifted, -radians(op.p0.z));
            p_stack[p_top] = rotated / sc;
            p_top = p_top + 1u;
        } else if k == 49u && p_top < 12u {
            var mp = p;
            if (op.flags & 1u) != 0u { mp.x = abs(mp.x); }
            if (op.flags & 2u) != 0u { mp.y = abs(mp.y); }
            p_stack[p_top] = mp;
            p_top = p_top + 1u;
        } else if k == 51u && p_top < 12u {
            let sec = 6.2831853 / f32(max(op.extra, 1u));
            let ang = atan2(p.y, p.x);
            let a = (fract(ang / sec + 0.5) - 0.5) * sec;
            let r = length(p);
            p_stack[p_top] = vec2<f32>(r * cos(a) - op.p0.x, r * sin(a));
            p_top = p_top + 1u;
        } else if k == 52u && p_top > 1u {
            p_top = p_top - 1u;
            if d_top >= 1u {
                d_stack[d_top - 1u] = d_stack[d_top - 1u] * max(op.p0.x, 1e-4);
            }
        }
    }
    if d_top == 0u { return 1e4; }
    return d_stack[0];
}

fn srgb_to_lin(c: vec3<f32>) -> vec3<f32> {
    return pow(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(2.2));
}

fn lin_to_srgb(c: vec3<f32>) -> vec3<f32> {
    return pow(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2));
}

fn aces_tonemap(x: vec3<f32>, exposure: f32) -> vec3<f32> {
    let e = pow(2.0, clamp(exposure, -6.0, 6.0));
    let v = max(x * e, vec3<f32>(0.0));
    return clamp((v * (2.51 * v + 0.03)) / (v * (2.43 * v + 0.59) + 0.14), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn sample_studio_env(rdir: vec3<f32>, rough: f32) -> vec3<f32> {
    let rp = rot2(rdir.xy, u.env_params.x);
    let az = atan2(rp.y, rp.x);
    let elev = clamp(rdir.z, -1.0, 1.0);
    let sharp = max(1.0 - rough * 0.85, 0.08);
    let pid = u32(u.film_opt_params.w);
    var col = vec3<f32>(0.15);
    if pid == 1u {
        let band = pow(cos(az * 4.0 + elev * 2.2) * 0.5 + 0.5, 1.5 + 14.0 * sharp);
        let hband = clamp(1.0 - abs(elev - 0.15) * (2.5 + 6.0 * sharp), 0.0, 1.0);
        let base = 0.09 + 0.12 * (elev * 0.5 + 0.5);
        col = vec3<f32>(base) + vec3<f32>(band * 1.15 + hband * 0.95) * vec3<f32>(1.0, 1.02, 1.06);
    } else if pid == 2u {
        let band = pow(sin(az * 2.5 - elev * 1.4) * 0.5 + 0.5, 1.4 + 8.0 * sharp);
        let h = clamp(elev * 0.5 + 0.5, 0.0, 1.0);
        col = mix(vec3<f32>(0.10, 0.07, 0.04), vec3<f32>(0.36, 0.28, 0.18), h)
            + band * vec3<f32>(1.15, 0.90, 0.55);
    } else if pid == 5u {
        let sa = pow(sin(rp.x * 3.0 + elev * 2.0) * 0.5 + 0.5, 2.0 + 10.0 * sharp);
        let sb = pow(cos(rp.y * 3.0 - elev * 2.0) * 0.5 + 0.5, 2.0 + 10.0 * sharp);
        col = vec3<f32>(0.04, 0.05, 0.10) + sa * vec3<f32>(0.95, 0.35, 0.85) + sb * vec3<f32>(0.15, 0.85, 1.15);
    } else {
        let h = clamp(elev * 0.5 + 0.5, 0.0, 1.0);
        col = mix(vec3<f32>(0.06, 0.07, 0.09), vec3<f32>(0.22, 0.25, 0.30), h);
        let sb1 = pow(clamp((-rp.y * 0.8 - rp.x * 0.5 + elev * 0.5) * 1.4, 0.0, 1.0), 2.0 + 10.0 * sharp);
        let sb2 = pow(clamp((rp.x * 0.9 + elev * 0.2) * 1.3, 0.0, 1.0), 2.5 + 14.0 * sharp);
        col = col + sb1 * 1.45 * vec3<f32>(1.05, 1.01, 0.95) + sb2 * 0.85 * vec3<f32>(0.78, 0.88, 1.08);
    }
    return col * u.env_params.y;
}

fn gpu_hash21(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(123.34, 456.21));
    let d = dot(q, q + vec2<f32>(45.32));
    return fract((q.x + q.y) * d);
}

fn gpu_value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (vec2<f32>(3.0) - 2.0 * f);
    let n00 = gpu_hash21(i);
    let n10 = gpu_hash21(i + vec2<f32>(1.0, 0.0));
    let n01 = gpu_hash21(i + vec2<f32>(0.0, 1.0));
    let n11 = gpu_hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(n00, n10, s.x), mix(n01, n11, s.x), s.y);
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let span = max(u.rect_meta.zw, vec2<f32>(1.0));
    let local_p = (in.uv - vec2<f32>(0.5)) * span;
    let recessed = u.op_meta.z > 0.5;
    let sh_layers = min(u32(u.aniso_params.w), 8u);

    var out_rgb = vec3<f32>(0.0);
    var out_a = 0.0;

    // 1. Beautiful-Shadows layered SDF outer shadow cascade
    if !recessed && sh_layers > 0u && u.shadow_offset.w > 0.001 {
        for (var si: u32 = 0u; si < sh_layers; si = si + 1u) {
            let t = f32(si + 1u) / f32(sh_layers);
            let off = u.shadow_offset.xy * pow(t, 1.85);
            let blur = (1.0 + u.shadow_offset.z * pow(t, 2.15));
            let alpha_s = u.shadow_offset.w * ((0.35 + 0.65 * (1.0 - t * 0.65)) / f32(sh_layers)) * 2.2;
            let d_sh = eval_sdf_bytecode(local_p - off);
            let eff = max(d_sh - u.shadow_color.w, 0.0);
            let sigma = max(blur * 0.55, 0.6);
            let fade = exp(-(eff * eff) / (2.0 * sigma * sigma));
            let sa = clamp(alpha_s * fade, 0.0, 1.0);
            out_rgb = out_rgb + u.shadow_color.rgb * sa * (1.0 - out_a);
            out_a = sa + out_a * (1.0 - sa);
        }
    }

    // 2. Analytic SDF coverage + 2.5D Cook-Torrance PBR surface shading
    let d = eval_sdf_bytecode(local_p);
    let px_scale = max(span.x / max(u.rect_meta.x, 1.0), span.y / max(u.rect_meta.y, 1.0));
    let aa = (0.78 / max(u.op_meta.y, 0.75)) * px_scale;
    let cov = smoothstep(aa, -aa, d);

    if cov > 0.001 {
        let grad_t = clamp(in.uv.y, 0.0, 1.0);
        let c_mix = mix(u.base_color.rgb, u.secondary_color.rgb, select(grad_t, 1.0 - grad_t * 0.65, recessed));
        var albedo = srgb_to_lin(c_mix);

        if u.bevel_grain.z > 1e-4 {
            let rp = rot2(local_p, -u.aniso_params.y);
            let sc = max(u.bevel_grain.w, 0.5);
            let nv = gpu_value_noise(vec2<f32>(rp.x / (sc * (1.0 + u.aniso_params.x * 12.0)), rp.y / sc));
            albedo = clamp(albedo + vec3<f32>((nv - 0.45) * u.bevel_grain.z * 0.35), vec3<f32>(0.0), vec3<f32>(1.0));
        }

        if u.op_meta.w < 0.5 {
            let flat_rgb = clamp(lin_to_srgb(albedo) + u.emission_color.rgb * u.emission_color.w, vec3<f32>(0.0), vec3<f32>(1.0));
            let sa = clamp(u.base_color.w * cov, 0.0, 1.0);
            out_rgb = flat_rgb * sa + out_rgb * (1.0 - sa);
            out_a = sa + out_a * (1.0 - sa);
            return vec4<f32>(out_rgb, out_a);
        }

        let bw = max(u.bevel_grain.x, 0.5);
        var nrm = vec3<f32>(0.0, 0.0, 1.0);
        if u.bevel_grain.y > 1e-4 && d < 0.0 && (-d) < bw {
            let eps = 0.5;
            let gx = eval_sdf_bytecode(local_p + vec2<f32>(eps, 0.0)) - eval_sdf_bytecode(local_p - vec2<f32>(eps, 0.0));
            let gy = eval_sdf_bytecode(local_p + vec2<f32>(0.0, eps)) - eval_sdf_bytecode(local_p - vec2<f32>(0.0, eps));
            let gl = length(vec2<f32>(gx, gy));
            let g2 = select(vec2<f32>(0.0), vec2<f32>(gx, gy) / max(gl, 1e-5), gl > 1e-5);
            let et = clamp(1.0 - (-d) / bw, 0.0, 1.0);
            let slp = clamp(u.bevel_grain.y, 0.0, 12.0) * et * select(0.45, -0.45, recessed);
            nrm = normalize(vec3<f32>(g2.x * slp, g2.y * slp, 1.0));
        }

        let rough = clamp(u.pbr_params.x, 0.04, 1.0);
        let metal = clamp(u.pbr_params.y, 0.0, 1.0);
        let alpha = max(rough * rough, 0.004);
        let n_dot_v = clamp(nrm.z, 0.04, 1.0);
        let dielec_f0 = pow((u.secondary_color.w - 1.0) / max(u.secondary_color.w + 1.0, 1.0), 2.0);
        var f0 = mix(vec3<f32>(max(dielec_f0, 0.04 * u.pbr_params.z)), albedo, metal);
        if u.coat_irid_params.w > 1e-4 {
            let opd = 2.0 * 1.38 * u.film_opt_params.x * max(n_dot_v, 0.15);
            let irid = vec3<f32>(
                0.5 + 0.5 * cos(6.28318 * opd / 630.0 + 3.14159),
                0.5 + 0.5 * cos(6.28318 * opd / 532.0 + 3.14159),
                0.5 + 0.5 * cos(6.28318 * opd / 465.0 + 3.14159),
            );
            f0 = mix(f0, irid, u.coat_irid_params.w * 0.65);
        }

        var lit = vec3<f32>(0.0);
        let lcnt = clamp(u32(u.env_params.w), 1u, 4u);
        for (var li: u32 = 0u; li < lcnt; li = li + 1u) {
            let lr = u.lights[li];
            let lkind = u32(lr.color_kind.w);
            var lvec = normalize(lr.dir_or_pos.xyz);
            var atten = 1.0;
            if lkind >= 1u {
                let lx = (lr.dir_or_pos.x - 0.5) * span.x;
                let ly = (lr.dir_or_pos.y - 0.5) * span.y;
                let delta = vec3<f32>(lx - local_p.x, ly - local_p.y, max(lr.dir_or_pos.z, 24.0));
                let dist = length(delta);
                lvec = delta / max(dist, 1e-4);
                let norm_d = clamp(dist / max(lr.cone_atten.x, 32.0), 0.0, 1.5);
                atten = pow(max(1.0 - norm_d * norm_d, 0.0), max(lr.cone_atten.y, 0.2));
            }
            let ndotl = max(dot(nrm, lvec), 0.0);
            let hvec = normalize(lvec + vec3<f32>(0.0, 0.0, 1.0));
            let ndoth = max(dot(nrm, hvec), 0.0);
            let vdoth = max(hvec.z, 0.0);

            let a2 = alpha * alpha;
            let d_denom = ndoth * ndoth * (a2 - 1.0) + 1.0;
            let ndf = a2 / max(3.14159265 * d_denom * d_denom, 1e-6);
            let gv = n_dot_v + sqrt(n_dot_v * n_dot_v * (1.0 - a2) + a2);
            let gl = max(ndotl, 0.01) + sqrt(max(ndotl, 0.01) * max(ndotl, 0.01) * (1.0 - a2) + a2);
            let geom = clamp(2.0 * n_dot_v * max(ndotl, 0.01) / max(gv * gl, 1e-5), 0.0, 1.0);
            let fres = f0 + (vec3<f32>(1.0) - f0) * pow(1.0 - vdoth, 5.0);
            let spec = (ndf * geom * fres / max(4.0 * n_dot_v * max(ndotl, 0.01), 0.04)) * u.pbr_params.z * ndotl;
            let kd = (vec3<f32>(1.0) - fres) * (1.0 - metal);
            let diff = kd * (albedo / 3.14159265) * ndotl;
            let coat = u.coat_irid_params.y * pow(ndoth, max(4.0, (1.0 - u.coat_irid_params.z) * 180.0)) * 0.25;
            let sheen = u.sheen_params.rgb * u.sheen_params.w * pow(1.0 - n_dot_v, 2.5) * ndotl;
            let lcol = srgb_to_lin(lr.color_kind.rgb);
            lit = lit + lcol * lr.dir_or_pos.w * atten * (diff * 2.2 + spec * 0.85 + vec3<f32>(coat) + sheen);
        }

        let refl_dir = vec3<f32>(-2.0 * n_dot_v * nrm.x, -2.0 * n_dot_v * nrm.y, 1.0 - 2.0 * n_dot_v * nrm.z);
        let env_col = sample_studio_env(refl_dir, rough);
        let f_env = f0 + (vec3<f32>(max(1.0 - rough, f0.x)) - f0) * pow(1.0 - n_dot_v, 5.0);
        let kd_env = (vec3<f32>(1.0) - f_env) * (1.0 - metal);
        let ao = clamp(u.ambient_color.w, 0.0, 1.0);
        lit = lit + albedo * kd_env * (0.28 + srgb_to_lin(u.ambient_color.rgb) * u.aniso_params.z * 0.85) * ao;
        lit = lit + env_col * f_env * u.pbr_params.w * ao * 0.72;
        lit = lit + srgb_to_lin(u.emission_color.rgb) * u.emission_color.w;

        let srgb = lin_to_srgb(aces_tonemap(lit, u.env_params.z));
        let sa = clamp(u.base_color.w * cov, 0.0, 1.0);
        out_rgb = srgb * sa + out_rgb * (1.0 - sa);
        out_a = sa + out_a * (1.0 - sa);
    }
    return vec4<f32>(clamp(out_rgb, vec3<f32>(0.0), vec3<f32>(1.0)), clamp(out_a, 0.0, 1.0));
}
"#;

/// Optical glass, Snell refraction, dispersion & Fresnel WGSL shader.
pub const GPU_OPTICAL_GLASS_WGSL: &str = r#"
struct OpticalGlassUniforms {
    rect_pad: vec4<f32>,      // [width_px, height_px, pad_px, dpi]
    corner_radii: vec4<f32>,  // [tl, tr, br, bl]
    tint_rgba: vec4<f32>,     // [r, g, b, opacity]
    optical_params: vec4<f32>,// [ior, refraction_px, dispersion, blur_px]
    glass_params: vec4<f32>,  // [transmission, absorption_density, edge_hl, curvature]
    env_params: vec4<f32>,    // [preset_id, rot_rad, intensity, has_backdrop]
};

@group(0) @binding(0) var<uniform> g: OpticalGlassUniforms;
@group(0) @binding(1) var backdrop_tex: texture_2d<f32>;
@group(0) @binding(2) var backdrop_sampler: sampler;

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VertexOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let pos = positions[idx];
    var out: VertexOut;
    out.position = vec4<f32>(pos, 0.0, 1.0);
    out.uv = vec2<f32>(pos.x * 0.5 + 0.5, 0.5 - pos.y * 0.5);
    return out;
}

fn glass_sd_rounded_box(p: vec2<f32>, b: vec2<f32>, radii: vec4<f32>) -> f32 {
    var r = radii.x;
    if p.x > 0.0 {
        r = select(radii.y, radii.z, p.y > 0.0);
    } else if p.y > 0.0 {
        r = radii.w;
    }
    let rc = clamp(r, 0.0, min(b.x, b.y));
    let q = abs(p) - b + vec2<f32>(rc);
    return min(max(q.x, q.y), 0.0) + length(max(q, vec2<f32>(0.0))) - rc;
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let w = max(g.rect_pad.x, 1.0);
    let h = max(g.rect_pad.y, 1.0);
    let half_ext = vec2<f32>(w * 0.5, h * 0.5);
    let p = in.uv * vec2<f32>(w, h) - half_ext;
    let d = glass_sd_rounded_box(p, half_ext, g.corner_radii);
    let cov = smoothstep(0.75, -0.75, d);
    if cov <= 0.001 {
        return vec4<f32>(0.0);
    }

    let eps = 1.0;
    let gx = glass_sd_rounded_box(p + vec2<f32>(eps, 0.0), half_ext, g.corner_radii)
           - glass_sd_rounded_box(p - vec2<f32>(eps, 0.0), half_ext, g.corner_radii);
    let gy = glass_sd_rounded_box(p + vec2<f32>(0.0, eps), half_ext, g.corner_radii)
           - glass_sd_rounded_box(p - vec2<f32>(0.0, eps), half_ext, g.corner_radii);
    let curve = (in.uv - vec2<f32>(0.5)) * 2.0 * g.glass_params.w;
    let rim = clamp(1.0 - max(-d, 0.0) / 14.0, 0.0, 1.0);
    let nrm = normalize(vec3<f32>(gx * rim * 0.6 + curve.x * 0.45, gy * rim * 0.6 + curve.y * 0.45, 1.0));

    let shift = (g.optical_params.x - 1.0) * g.optical_params.y * 0.003;
    let disp = g.optical_params.z * 0.45;
    let blur_uv = g.optical_params.w / vec2<f32>(w, h) * 0.5;
    let base_uv = clamp(in.uv - nrm.xy * shift, vec2<f32>(0.0), vec2<f32>(1.0));

    var trans_col = g.tint_rgba.rgb * 0.65;
    if g.env_params.w > 0.5 {
        let r_uv = clamp(base_uv + nrm.xy * shift * disp, vec2<f32>(0.0), vec2<f32>(1.0));
        let b_uv = clamp(base_uv - nrm.xy * shift * disp, vec2<f32>(0.0), vec2<f32>(1.0));
        let sr = textureSample(backdrop_tex, backdrop_sampler, r_uv).r;
        let sg = textureSample(backdrop_tex, backdrop_sampler, base_uv).g;
        let sb = textureSample(backdrop_tex, backdrop_sampler, b_uv).b;
        let bx = textureSample(backdrop_tex, backdrop_sampler, clamp(base_uv + vec2<f32>(blur_uv.x, 0.0), vec2<f32>(0.0), vec2<f32>(1.0))).rgb;
        let by = textureSample(backdrop_tex, backdrop_sampler, clamp(base_uv + vec2<f32>(0.0, blur_uv.y), vec2<f32>(0.0), vec2<f32>(1.0))).rgb;
        trans_col = mix(vec3<f32>(sr, sg, sb), (bx + by) * 0.5, 0.45);
    }

    let f0 = pow((g.optical_params.x - 1.0) / max(g.optical_params.x + 1.0, 1.0), 2.0);
    let fres = clamp(f0 + (1.0 - f0) * pow(1.0 - clamp(nrm.z, 0.0, 1.0), 5.0), 0.02, 0.96);
    let refl = vec3<f32>(0.85, 0.92, 1.0) * (0.25 + 0.75 * max(-nrm.y, 0.0)) * g.env_params.z;
    let edge_glint = clamp(1.0 - max(-d, 0.0) / 5.0, 0.0, 1.0) * g.glass_params.z * 0.45;
    let tinted = mix(trans_col, g.tint_rgba.rgb, clamp(g.glass_params.y * 0.35, 0.0, 0.85));
    let out_rgb = clamp(mix(tinted, refl, fres) + vec3<f32>(edge_glint), vec3<f32>(0.0), vec3<f32>(1.0));
    let eff_a = clamp(g.tint_rgba.a * cov + edge_glint * 0.3 * cov, 0.0, 1.0);
    return vec4<f32>(out_rgb * eff_a, eff_a);
}
"#;

/// Sharp-corner MSDF / MTSDF icon shader using 3-channel median reconstruction.
pub const GPU_MSDF_ICON_WGSL: &str = r#"
struct MsdfUniforms {
    color: vec4<f32>,
    params: vec4<f32>, // [px_range, tex_w, tex_h, outline_px]
};

@group(0) @binding(0) var<uniform> m: MsdfUniforms;
@group(0) @binding(1) var msdf_tex: texture_2d<f32>;
@group(0) @binding(2) var msdf_sampler: sampler;

struct VertexOut {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VertexOut {
    var positions = array<vec2<f32>, 3>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(3.0, -1.0),
        vec2<f32>(-1.0, 3.0),
    );
    let pos = positions[idx];
    var out: VertexOut;
    out.position = vec4<f32>(pos, 0.0, 1.0);
    out.uv = vec2<f32>(pos.x * 0.5 + 0.5, 0.5 - pos.y * 0.5);
    return out;
}

fn median3(r: f32, g: f32, b: f32) -> f32 {
    return max(min(r, g), min(max(r, g), b));
}

@fragment
fn fs_main(in: VertexOut) -> @location(0) vec4<f32> {
    let s = textureSample(msdf_tex, msdf_sampler, in.uv);
    let sd = median3(s.r, s.g, s.b) - 0.5;
    let screen_px = max(m.params.x, 2.0) * sd;
    let a = clamp(screen_px + 0.5, 0.0, 1.0) * m.color.a;
    return vec4<f32>(m.color.rgb * a, a);
}
"#;

/// Host-side uniform buffer serialized directly to GPU for `OpticalGlassCallback`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OpticalGlassUniforms {
    pub rect_pad: [f32; 4],
    pub corner_radii: [f32; 4],
    pub tint_rgba: [f32; 4],
    pub optical_params: [f32; 4],
    pub glass_params: [f32; 4],
    pub env_params: [f32; 4],
}

impl Default for OpticalGlassUniforms {
    fn default() -> Self {
        Self {
            rect_pad: [128.0, 64.0, 0.0, 1.0],
            corner_radii: [10.0; 4],
            tint_rgba: [0.85, 0.94, 1.0, 0.68],
            optical_params: [1.52, 12.0, 0.14, 6.0],
            glass_params: [0.82, 0.20, 0.55, 0.25],
            env_params: [0.0, 0.0, 1.0, 0.0],
        }
    }
}

impl OpticalGlassUniforms {
    pub fn byte_len() -> usize {
        6 * 16
    }

    pub fn to_bytes(&self) -> [u8; 96] {
        let mut out = [0u8; 96];
        let groups = [
            self.rect_pad,
            self.corner_radii,
            self.tint_rgba,
            self.optical_params,
            self.glass_params,
            self.env_params,
        ];
        for (gi, v) in groups.iter().enumerate() {
            for (ci, f) in v.iter().enumerate() {
                let off = (gi * 4 + ci) * 4;
                out[off..off + 4].copy_from_slice(&f.to_le_bytes());
            }
        }
        out
    }
}

/// Host-side uniform buffer serialized directly to GPU for `SdfGpuCallback`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct SdfGpuUniforms {
    pub rect_meta: [f32; 4],
    pub op_meta: [f32; 4],
    pub base_color: [f32; 4],
    pub secondary_color: [f32; 4],
    pub emission_color: [f32; 4],
    pub pbr_params: [f32; 4],
    pub bevel_grain: [f32; 4],
    pub aniso_params: [f32; 4],
    pub sheen_params: [f32; 4],
    pub coat_irid_params: [f32; 4],
    pub film_opt_params: [f32; 4],
    pub tex_height_params: [f32; 4],
    pub env_params: [f32; 4],
    pub ambient_color: [f32; 4],
    pub shadow_offset: [f32; 4],
    pub shadow_color: [f32; 4],
    pub lights: [GpuLightRecord; MAX_GPU_LIGHTS],
    pub ops: [SdfGpuOpRecord; MAX_GPU_SDF_OPS],
}

impl Default for SdfGpuUniforms {
    fn default() -> Self {
        Self {
            rect_meta: [128.0, 128.0, 128.0, 128.0],
            op_meta: [0.0, 1.0, 0.0, 2.0],
            base_color: [0.7, 0.6, 0.3, 1.0],
            secondary_color: [0.4, 0.3, 0.15, 1.5],
            emission_color: [0.0, 0.0, 0.0, 0.0],
            pbr_params: [0.35, 0.85, 0.75, 0.65],
            bevel_grain: [4.0, 2.0, 0.08, 2.0],
            aniso_params: [0.6, 0.0, 0.25, 4.0],
            sheen_params: [1.0, 1.0, 1.0, 0.0],
            coat_irid_params: [0.5, 0.0, 0.12, 0.0],
            film_opt_params: [380.0, 0.0, 0.0, 0.0],
            tex_height_params: [0.0, 4.0, 0.0, 0.0],
            env_params: [0.0, 1.0, 0.0, 1.0],
            ambient_color: [0.6, 0.7, 0.8, 1.0],
            shadow_offset: [5.0, 5.0, 12.0, 0.45],
            shadow_color: [0.02, 0.03, 0.05, 0.0],
            lights: [GpuLightRecord::default(); MAX_GPU_LIGHTS],
            ops: [SdfGpuOpRecord::default(); MAX_GPU_SDF_OPS],
        }
    }
}

fn env_preset_to_f32(p: StudioEnvironmentPreset) -> f32 {
    match p {
        StudioEnvironmentPreset::StudioSoftbox => 0.0,
        StudioEnvironmentPreset::ChromeStrips => 1.0,
        StudioEnvironmentPreset::WarmBrassHall => 2.0,
        StudioEnvironmentPreset::DarkObsidianRim => 3.0,
        StudioEnvironmentPreset::DaylightHorizon => 4.0,
        StudioEnvironmentPreset::NeonCyberGrid => 5.0,
    }
}

impl SdfGpuUniforms {
    /// Lower an `SdfNode` + material + lighting + shadow into `SdfGpuUniforms` if ops fit `MAX_GPU_SDF_OPS`.
    #[allow(clippy::too_many_arguments)]
    pub fn try_from_scene(
        sdf: &SdfNode,
        lib: &SdfLibrary,
        mat: &ProceduralMaterialSpec,
        env: &LightingEnvironment,
        shadow: Option<&ProceduralShadowSpec>,
        rect: Rect,
        dpi_scale: f32,
        local_span_px: [f32; 2],
    ) -> Option<Self> {
        let bytecode = sdf.compile_bytecode(lib).ok()?;
        if !bytecode.gpu_supported || bytecode.ops.len() > MAX_GPU_SDF_OPS {
            return None;
        }
        let mut ops = [SdfGpuOpRecord::default(); MAX_GPU_SDF_OPS];
        for (i, op) in bytecode.ops.iter().enumerate() {
            ops[i] = *op;
        }
        let c1 = parse_hex_rgb_f32(&mat.base_color);
        let c2 = mat
            .secondary_color
            .as_deref()
            .map(parse_hex_rgb_f32)
            .unwrap_or([c1[0] * 0.78, c1[1] * 0.78, c1[2] * 0.78]);
        let em = parse_hex_rgb_f32(&mat.emission_color);
        let sh_col_rgb = parse_hex_rgb_f32(&mat.sheen_color);
        let amb = parse_hex_rgb_f32(&env.ambient_color);

        let mut gpu_lights = [GpuLightRecord::default(); MAX_GPU_LIGHTS];
        let mut lcount = 0usize;
        for l in env
            .lights
            .iter()
            .filter(|l| l.kind != LightKind::Ambient)
            .take(MAX_GPU_LIGHTS)
        {
            let lrgb = l.resolved_rgb();
            let ldir = l.direction_vec3();
            let kind_id = match l.kind {
                LightKind::Directional | LightKind::Ambient => 0.0,
                LightKind::Point => 1.0,
                LightKind::Spot => 2.0,
                LightKind::Area => 3.0,
            };
            let pos_or_dir = if l.kind == LightKind::Directional {
                [ldir[0], ldir[1], ldir[2], l.intensity]
            } else {
                let p = l.position_norm.unwrap_or([0.3, 0.25]);
                [p[0], p[1], l.distance_px, l.intensity]
            };
            gpu_lights[lcount] = GpuLightRecord {
                dir_or_pos: pos_or_dir,
                color_kind: [lrgb[0], lrgb[1], lrgb[2], kind_id],
                cone_atten: [
                    l.attenuation_radius_px,
                    l.falloff_exponent,
                    l.spot_inner_deg.to_radians().cos(),
                    l.spot_outer_deg.to_radians().cos(),
                ],
            };
            lcount += 1;
        }
        if lcount == 0 {
            let def = doofusdock_core::LightSourceSpec::default();
            let ldir = def.direction_vec3();
            let lrgb = def.resolved_rgb();
            gpu_lights[0] = GpuLightRecord {
                dir_or_pos: [ldir[0], ldir[1], ldir[2], def.intensity],
                color_kind: [lrgb[0], lrgb[1], lrgb[2], 0.0],
                cone_atten: [def.attenuation_radius_px, def.falloff_exponent, 0.9, 0.7],
            };
            lcount = 1;
        }

        let (recessed, sh_layers, sh_off, sh_col) = if let Some(sh) = shadow {
            let layers = generate_layered_shadows(env, sh, c1);
            let max_off = layers.last().map(|l| l.offset_px).unwrap_or([4.0, 4.0]);
            let sc = parse_hex_rgb_f32(&sh.color);
            (
                sh.inner_shadow || sh.elevation_px < 0.0,
                sh.layers.clamp(1, 8) as f32,
                [
                    max_off[0],
                    max_off[1],
                    sh.elevation_px.abs() * 2.1 * sh.softness,
                    sh.opacity,
                ],
                [sc[0], sc[1], sc[2], sh.spread_px],
            )
        } else {
            (false, 0.0, [0.0; 4], [0.0; 4])
        };

        let tier_flag = match (mat.shading_mode, mat.shading_tier) {
            (doofusdock_core::MaterialShadingMode::StylizedFlat, _)
            | (_, doofusdock_core::MaterialShadingTier::Flat) => 0.0,
            (_, doofusdock_core::MaterialShadingTier::FastPbr) => 1.0,
            (_, doofusdock_core::MaterialShadingTier::FullPbr) => 2.0,
        };

        Some(Self {
            rect_meta: [
                rect.width().max(1.0),
                rect.height().max(1.0),
                local_span_px[0].max(1.0),
                local_span_px[1].max(1.0),
            ],
            op_meta: [
                bytecode.ops.len() as f32,
                dpi_scale.max(1.0),
                if recessed { 1.0 } else { 0.0 },
                tier_flag,
            ],
            base_color: [c1[0], c1[1], c1[2], mat.opacity],
            secondary_color: [c2[0], c2[1], c2[2], mat.ior],
            emission_color: [em[0], em[1], em[2], mat.emission_strength],
            pbr_params: [
                mat.roughness,
                mat.metallic,
                mat.specular_strength,
                mat.reflectivity,
            ],
            bevel_grain: [
                mat.bevel_width_px,
                mat.bevel_depth_px,
                mat.grain_intensity,
                mat.grain_scale_px,
            ],
            aniso_params: [
                mat.anisotropy,
                mat.anisotropy_angle_deg.to_radians(),
                env.ambient_intensity,
                sh_layers,
            ],
            sheen_params: [
                sh_col_rgb[0],
                sh_col_rgb[1],
                sh_col_rgb[2],
                mat.sheen_intensity,
            ],
            coat_irid_params: [
                mat.sheen_roughness,
                mat.clearcoat,
                mat.clearcoat_roughness,
                mat.iridescence,
            ],
            film_opt_params: [
                mat.thin_film_thickness_nm,
                mat.transmission,
                mat.subsurface_strength,
                env_preset_to_f32(env.environment.preset),
            ],
            tex_height_params: [
                mat.procedural_texture
                    .as_ref()
                    .map_or(0.0, |t| t.layers.len() as f32),
                mat.procedural_texture
                    .as_ref()
                    .and_then(|t| t.layers.first())
                    .map_or(mat.grain_scale_px, |l| l.scale_px),
                mat.height_map.as_ref().map_or(0.0, |h| h.strength),
                mat.height_map.as_ref().map_or(0.0, |h| h.bump_height_px),
            ],
            env_params: [
                env.environment.rotation_deg.to_radians(),
                env.environment.intensity,
                env.environment.exposure,
                lcount as f32,
            ],
            ambient_color: [amb[0], amb[1], amb[2], mat.ambient_occlusion],
            shadow_offset: sh_off,
            shadow_color: sh_col,
            lights: gpu_lights,
            ops,
        })
    }

    pub fn byte_len() -> usize {
        16 * 16 + MAX_GPU_LIGHTS * 48 + MAX_GPU_SDF_OPS * 48
    }

    /// Deterministic little-endian serialization matching WGSL `SdfGpuUniforms`.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(Self::byte_len());
        let header = [
            self.rect_meta,
            self.op_meta,
            self.base_color,
            self.secondary_color,
            self.emission_color,
            self.pbr_params,
            self.bevel_grain,
            self.aniso_params,
            self.sheen_params,
            self.coat_irid_params,
            self.film_opt_params,
            self.tex_height_params,
            self.env_params,
            self.ambient_color,
            self.shadow_offset,
            self.shadow_color,
        ];
        for v in header {
            for f in v {
                out.extend_from_slice(&f.to_le_bytes());
            }
        }
        for l in &self.lights {
            for v in [l.dir_or_pos, l.color_kind, l.cone_atten] {
                for f in v {
                    out.extend_from_slice(&f.to_le_bytes());
                }
            }
        }
        for op in &self.ops {
            out.extend_from_slice(&op.kind.to_le_bytes());
            out.extend_from_slice(&op.flags.to_le_bytes());
            out.extend_from_slice(&op.extra.to_le_bytes());
            out.extend_from_slice(&op.pad.to_le_bytes());
            for f in op.p0 {
                out.extend_from_slice(&f.to_le_bytes());
            }
            for f in op.p1 {
                out.extend_from_slice(&f.to_le_bytes());
            }
        }
        out
    }
}

/// Zero-readback `egui_wgpu::CallbackTrait` painting one SDF surface directly on GPU.
#[derive(Clone, Debug)]
pub struct SdfGpuCallback {
    pub uniforms: SdfGpuUniforms,
    slot_offset: Arc<AtomicU32>,
}

impl SdfGpuCallback {
    pub fn new(uniforms: SdfGpuUniforms) -> Self {
        Self {
            uniforms,
            slot_offset: Arc::new(AtomicU32::new(0)),
        }
    }
}

impl egui_wgpu::CallbackTrait for SdfGpuCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen_descriptor: &egui_wgpu::ScreenDescriptor,
        _egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let state = callback_resources
            .entry::<WgpuEffectPipelineState>()
            .or_insert_with(|| {
                WgpuEffectPipelineState::new(device, wgpu::TextureFormat::Bgra8Unorm)
            });
        let idx = state.sdf_cursor.fetch_add(1, Ordering::Relaxed) % MAX_DYNAMIC_DRAWS_PER_FRAME;
        let offset = (idx as u32) * state.sdf_stride;
        self.slot_offset.store(offset, Ordering::Relaxed);
        queue.write_buffer(
            &state.sdf_slab_buffer,
            u64::from(offset),
            &self.uniforms.to_bytes(),
        );
        Vec::new()
    }

    fn finish_prepare(
        &self,
        _device: &wgpu::Device,
        _queue: &wgpu::Queue,
        _egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(state) = callback_resources.get::<WgpuEffectPipelineState>() {
            state.reset_frame_cursors();
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        callback_resources: &egui_wgpu::CallbackResources,
    ) {
        let Some(state) = callback_resources.get::<WgpuEffectPipelineState>() else {
            return;
        };
        let offset = self.slot_offset.load(Ordering::Relaxed);
        render_pass.set_pipeline(&state.sdf_pipeline);
        render_pass.set_bind_group(0, &state.sdf_bind_group, &[offset]);
        render_pass.draw(0..3, 0..1);
    }
}

/// Schedule a zero-readback GPU SDF render callback directly into `egui::Painter`.
pub fn paint_gpu_sdf_surface(painter: &egui::Painter, rect: Rect, uniforms: SdfGpuUniforms) {
    let cb = egui_wgpu::Callback::new_paint_callback(rect, SdfGpuCallback::new(uniforms));
    painter.add(cb);
}

/// Zero-readback `egui_wgpu::CallbackTrait` painting optical glass & refraction directly on GPU.
#[derive(Clone, Debug)]
pub struct OpticalGlassCallback {
    pub uniforms: OpticalGlassUniforms,
    slot_offset: Arc<AtomicU32>,
}

impl OpticalGlassCallback {
    pub fn new(uniforms: OpticalGlassUniforms) -> Self {
        Self {
            uniforms,
            slot_offset: Arc::new(AtomicU32::new(0)),
        }
    }
}

impl egui_wgpu::CallbackTrait for OpticalGlassCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen_descriptor: &egui_wgpu::ScreenDescriptor,
        _egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let state = callback_resources
            .entry::<WgpuEffectPipelineState>()
            .or_insert_with(|| {
                WgpuEffectPipelineState::new(device, wgpu::TextureFormat::Bgra8Unorm)
            });
        let idx =
            state.optical_cursor.fetch_add(1, Ordering::Relaxed) % MAX_DYNAMIC_DRAWS_PER_FRAME;
        let offset = (idx as u32) * state.optical_stride;
        self.slot_offset.store(offset, Ordering::Relaxed);
        queue.write_buffer(
            &state.optical_slab_buffer,
            u64::from(offset),
            &self.uniforms.to_bytes(),
        );
        Vec::new()
    }

    fn finish_prepare(
        &self,
        _device: &wgpu::Device,
        _queue: &wgpu::Queue,
        _egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(state) = callback_resources.get::<WgpuEffectPipelineState>() {
            state.reset_frame_cursors();
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        callback_resources: &egui_wgpu::CallbackResources,
    ) {
        let Some(state) = callback_resources.get::<WgpuEffectPipelineState>() else {
            return;
        };
        let offset = self.slot_offset.load(Ordering::Relaxed);
        render_pass.set_pipeline(&state.optical_pipeline);
        render_pass.set_bind_group(0, &state.optical_bind_group, &[offset]);
        render_pass.draw(0..3, 0..1);
    }
}

/// Schedule a zero-readback GPU optical glass callback directly into `egui::Painter`.
pub fn paint_gpu_optical_glass(
    painter: &egui::Painter,
    rect: Rect,
    uniforms: OpticalGlassUniforms,
) {
    let cb = egui_wgpu::Callback::new_paint_callback(rect, OpticalGlassCallback::new(uniforms));
    painter.add(cb);
}

fn create_sampled_pass_pipeline(
    device: &wgpu::Device,
    label: &str,
    shader: &wgpu::ShaderModule,
    fs_entry: &str,
    layout: &wgpu::PipelineLayout,
    target_format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: Some(layout),
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some(fs_entry),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: target_format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn align_up_u32(val: u32, align: u32) -> u32 {
    let a = align.max(1);
    val.div_ceil(a) * a
}

impl WgpuEffectPipelineState {
    fn reset_frame_cursors(&self) {
        self.effect_cursor.store(0, Ordering::Relaxed);
        self.sdf_cursor.store(0, Ordering::Relaxed);
        self.optical_cursor.store(0, Ordering::Relaxed);
    }

    fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat) -> Self {
        let min_align = device.limits().min_uniform_buffer_offset_alignment.max(256);
        let effect_stride = align_up_u32(160, min_align);
        let sdf_stride = align_up_u32(SdfGpuUniforms::byte_len() as u32, min_align);
        let optical_stride = align_up_u32(OpticalGlassUniforms::byte_len() as u32, min_align);

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("DoofusDock GPU effect action shader"),
            source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(GPU_EFFECT_ACTION_WGSL)),
        });
        let kawase_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("DoofusDock GPU Kawase ping-pong shader"),
            source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(GPU_KAWASE_PASS_WGSL)),
        });
        let backdrop_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("DoofusDock GPU scene backdrop shader"),
            source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(
                GPU_BACKDROP_COMPOSITE_WGSL,
            )),
        });
        let optical_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("DoofusDock GPU optical glass shader"),
            source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(GPU_OPTICAL_GLASS_WGSL)),
        });
        let msdf_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("DoofusDock GPU MSDF icon shader"),
            source: wgpu::ShaderSource::Wgsl(std::borrow::Cow::Borrowed(GPU_MSDF_ICON_WGSL)),
        });

        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("DoofusDock GPU effect uniform layout"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: true,
                    min_binding_size: NonZeroU64::new(160),
                },
                count: None,
            }],
        });
        let sampled_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("DoofusDock GPU sampled pass layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let optical_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("DoofusDock GPU optical glass layout"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: NonZeroU64::new(OpticalGlassUniforms::byte_len() as u64),
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });

        let sampled_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("DoofusDock GPU sampled pipeline layout"),
                bind_group_layouts: &[Some(&sampled_layout)],
                immediate_size: 0,
            });
        let optical_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("DoofusDock GPU optical pipeline layout"),
                bind_group_layouts: &[Some(&optical_layout)],
                immediate_size: 0,
            });
        let kawase_downsample_pipeline = create_sampled_pass_pipeline(
            device,
            "DoofusDock GPU Kawase downsample",
            &kawase_shader,
            "fs_downsample",
            &sampled_pipeline_layout,
            target_format,
        );
        let kawase_upsample_pipeline = create_sampled_pass_pipeline(
            device,
            "DoofusDock GPU Kawase upsample",
            &kawase_shader,
            "fs_upsample",
            &sampled_pipeline_layout,
            target_format,
        );
        let backdrop_pipeline = create_sampled_pass_pipeline(
            device,
            "DoofusDock GPU backdrop blur",
            &backdrop_shader,
            "fs_main",
            &sampled_pipeline_layout,
            target_format,
        );
        let optical_pipeline = create_sampled_pass_pipeline(
            device,
            "DoofusDock GPU optical glass",
            &optical_shader,
            "fs_main",
            &optical_pipeline_layout,
            target_format,
        );
        let msdf_pipeline = create_sampled_pass_pipeline(
            device,
            "DoofusDock GPU MSDF icon",
            &msdf_shader,
            "fs_main",
            &sampled_pipeline_layout,
            target_format,
        );

        let effect_slab_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("DoofusDock GPU effect dynamic slab"),
            size: u64::from(effect_stride) * (MAX_DYNAMIC_DRAWS_PER_FRAME as u64),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let effect_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("DoofusDock GPU effect uniform bind group"),
            layout: &bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &effect_slab_buffer,
                    offset: 0,
                    size: NonZeroU64::new(160),
                }),
            }],
        });

        let fallback_tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("DoofusDock fallback 1x1 backdrop"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: target_format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let fallback_view = fallback_tex.create_view(&wgpu::TextureViewDescriptor::default());
        let linear_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("DoofusDock GPU linear clamp sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let optical_slab_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("DoofusDock GPU optical dynamic slab"),
            size: u64::from(optical_stride) * (MAX_DYNAMIC_DRAWS_PER_FRAME as u64),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let optical_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("DoofusDock GPU optical bind group"),
            layout: &optical_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &optical_slab_buffer,
                        offset: 0,
                        size: NonZeroU64::new(OpticalGlassUniforms::byte_len() as u64),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&fallback_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&linear_sampler),
                },
            ],
        });

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("DoofusDock GPU effect pipeline layout"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });
        let sdf_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("DoofusDock GPU SDF uniform layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: NonZeroU64::new(SdfGpuUniforms::byte_len() as u64),
                    },
                    count: None,
                }],
            });
        let sdf_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("DoofusDock GPU SDF pipeline layout"),
            bind_group_layouts: &[Some(&sdf_bind_group_layout)],
            immediate_size: 0,
        });
        let sdf_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("DoofusDock GPU SDF Surface"),
            source: wgpu::ShaderSource::Wgsl(GPU_SDF_SURFACE_WGSL.into()),
        });
        let sdf_slab_buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("DoofusDock GPU SDF dynamic slab"),
            size: u64::from(sdf_stride) * (MAX_DYNAMIC_DRAWS_PER_FRAME as u64),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sdf_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("DoofusDock GPU SDF bind group"),
            layout: &sdf_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &sdf_slab_buffer,
                    offset: 0,
                    size: NonZeroU64::new(SdfGpuUniforms::byte_len() as u64),
                }),
            }],
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("DoofusDock GPU effect action pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sdf_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("DoofusDock GPU SDF surface pipeline"),
            layout: Some(&sdf_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &sdf_shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &sdf_shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self {
            pipeline,
            kawase_downsample_pipeline,
            kawase_upsample_pipeline,
            backdrop_pipeline,
            bind_group_layout,
            effect_slab_buffer,
            effect_bind_group,
            effect_stride,
            effect_cursor: AtomicUsize::new(0),
            sdf_pipeline,
            sdf_slab_buffer,
            sdf_bind_group,
            sdf_stride,
            sdf_cursor: AtomicUsize::new(0),
            optical_pipeline,
            optical_slab_buffer,
            optical_bind_group,
            optical_stride,
            optical_cursor: AtomicUsize::new(0),
            msdf_pipeline,
            ping_pong_pool: GpuPingPongPool::default(),
            scene_backdrop: SceneBackdropCapture::default(),
        }
    }
}

/// Register the shared GPU effect pipeline into `egui_wgpu`'s `CallbackResources`
/// using the window surface's exact `target_format`.
pub fn register_wgpu_effect_resources(render_state: &egui_wgpu::RenderState) {
    let state = WgpuEffectPipelineState::new(&render_state.device, render_state.target_format);
    let mut renderer = render_state.renderer.write();
    renderer.callback_resources.insert(state);
}

/// Zero-readback `egui_wgpu::CallbackTrait` painting one GPU-accelerated `EffectActionSpec`.
#[derive(Clone, Debug)]
pub struct WgpuEffectCallback {
    pub uniforms: GpuEffectUniforms,
    slot_offset: Arc<AtomicU32>,
}

impl WgpuEffectCallback {
    pub fn new(uniforms: GpuEffectUniforms) -> Self {
        Self {
            uniforms,
            slot_offset: Arc::new(AtomicU32::new(0)),
        }
    }
}

impl egui_wgpu::CallbackTrait for WgpuEffectCallback {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _screen_descriptor: &egui_wgpu::ScreenDescriptor,
        _egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        let state = callback_resources
            .entry::<WgpuEffectPipelineState>()
            .or_insert_with(|| {
                WgpuEffectPipelineState::new(device, wgpu::TextureFormat::Bgra8Unorm)
            });
        let _ = (
            &state.bind_group_layout,
            &state.kawase_downsample_pipeline,
            &state.kawase_upsample_pipeline,
            &state.backdrop_pipeline,
            &state.msdf_pipeline,
            state.ping_pong_pool.len(),
            &state.scene_backdrop,
        );
        let idx = state.effect_cursor.fetch_add(1, Ordering::Relaxed) % MAX_DYNAMIC_DRAWS_PER_FRAME;
        let offset = (idx as u32) * state.effect_stride;
        self.slot_offset.store(offset, Ordering::Relaxed);
        queue.write_buffer(
            &state.effect_slab_buffer,
            u64::from(offset),
            &self.uniforms.to_bytes(),
        );
        Vec::new()
    }

    fn finish_prepare(
        &self,
        _device: &wgpu::Device,
        _queue: &wgpu::Queue,
        _egui_encoder: &mut wgpu::CommandEncoder,
        callback_resources: &mut egui_wgpu::CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(state) = callback_resources.get::<WgpuEffectPipelineState>() {
            state.reset_frame_cursors();
        }
        Vec::new()
    }

    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        callback_resources: &egui_wgpu::CallbackResources,
    ) {
        let Some(state) = callback_resources.get::<WgpuEffectPipelineState>() else {
            return;
        };
        let offset = self.slot_offset.load(Ordering::Relaxed);
        render_pass.set_pipeline(&state.pipeline);
        render_pass.set_bind_group(0, &state.effect_bind_group, &[offset]);
        render_pass.draw(0..3, 0..1);
    }
}

/// Schedule a zero-readback GPU effect callback directly into an `egui::Painter`.
pub fn paint_gpu_effect_callback(painter: &egui::Painter, rect: Rect, uniforms: GpuEffectUniforms) {
    let pad = uniforms.rect_pad[2].max(0.0);
    let callback = egui_wgpu::Callback::new_paint_callback(
        rect.expand(pad),
        WgpuEffectCallback::new(uniforms),
    );
    painter.add(callback);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shader_validation::{WgslStage, compile_wgsl_entry_point_to_spirv};
    use doofusdock_core::builtin_effect_action_presets;
    use egui::pos2;

    #[test]
    fn gpu_effect_wgsl_compiles_both_stages_to_spirv() {
        let vs = compile_wgsl_entry_point_to_spirv(GPU_EFFECT_ACTION_WGSL, "vs_main")
            .expect("vs_main compiles cleanly");
        assert_eq!(vs.stage, WgslStage::Vertex);
        assert!(!vs.words.is_empty());

        let fs = compile_wgsl_entry_point_to_spirv(GPU_EFFECT_ACTION_WGSL, "fs_main")
            .expect("fs_main compiles cleanly");
        assert_eq!(fs.stage, WgslStage::Fragment);
        assert!(!fs.words.is_empty());
    }

    #[test]
    fn lowers_all_builtin_cuivre_presets_to_finite_gpu_uniforms() {
        let rect = Rect::from_min_size(pos2(10.0, 20.0), egui::vec2(140.0, 44.0));
        let contour = ContourSpec::Rect {
            corner_radii_px: [6.0; 4],
        };
        for preset in builtin_effect_action_presets() {
            let params = BTreeMap::from([("glow_intensity".into(), 1.75)]);
            let u = lower_effect_action_to_gpu_uniforms(&preset, &contour, rect, &params, 1.5, 0.4);
            let bytes = u.to_bytes();
            assert_eq!(bytes.len(), 160);
            assert_eq!(u.rect_pad[0], 140.0);
            assert_eq!(u.rect_pad[1], 44.0);
            assert_eq!(u.glow_params[2], 1.75);
            assert_eq!(u.live_params[0], 1.5);
            assert_eq!(u.live_params[1], 0.4);
        }
    }

    #[test]
    fn gpu_kawase_and_backdrop_wgsl_compile_all_stages_to_spirv() {
        let k_vs = compile_wgsl_entry_point_to_spirv(GPU_KAWASE_PASS_WGSL, "vs_main").unwrap();
        assert_eq!(k_vs.stage, WgslStage::Vertex);
        let k_down =
            compile_wgsl_entry_point_to_spirv(GPU_KAWASE_PASS_WGSL, "fs_downsample").unwrap();
        assert_eq!(k_down.stage, WgslStage::Fragment);
        let k_up = compile_wgsl_entry_point_to_spirv(GPU_KAWASE_PASS_WGSL, "fs_upsample").unwrap();
        assert_eq!(k_up.stage, WgslStage::Fragment);

        let b_vs =
            compile_wgsl_entry_point_to_spirv(GPU_BACKDROP_COMPOSITE_WGSL, "vs_main").unwrap();
        assert_eq!(b_vs.stage, WgslStage::Vertex);
        let b_fs =
            compile_wgsl_entry_point_to_spirv(GPU_BACKDROP_COMPOSITE_WGSL, "fs_main").unwrap();
        assert_eq!(b_fs.stage, WgslStage::Fragment);
    }

    #[test]
    fn gpu_ping_pong_pass_planner_bounds_slots_and_links_stage_trace() {
        let amber = doofusdock_core::find_builtin_effect_action("action.cuivre.amber_metal_active")
            .unwrap();
        let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(64.0, 32.0));
        let contour = ContourSpec::Rect {
            corner_radii_px: [6.0; 4],
        };
        let (amber_plan, amber_trace) =
            build_gpu_effect_stage_trace(&amber, &contour, rect, &BTreeMap::new(), None, false)
                .unwrap();
        assert!(amber_plan.max_live_textures <= 4);
        assert!(
            amber_plan
                .passes
                .iter()
                .any(|p| matches!(p.kind, GpuEffectPassKind::KawaseDownsample { .. }))
        );
        assert!(
            amber_plan
                .passes
                .iter()
                .any(|p| matches!(p.kind, GpuEffectPassKind::KawaseUpsample { .. }))
        );
        assert_eq!(amber_trace.stages.len(), amber.steps.len());

        let glass =
            doofusdock_core::find_builtin_effect_action("action.glass.frosted_surface").unwrap();
        let glass_plan = plan_gpu_effect_passes(&glass, 96, 48, true).unwrap();
        assert!(glass_plan.uses_scene_backdrop);
        assert!(glass_plan.max_live_textures <= 4);
        assert!(
            glass_plan
                .passes
                .iter()
                .any(|p| p.kind == GpuEffectPassKind::BackdropSampleBlur)
        );
    }

    #[test]
    fn gpu_sdf_surface_wgsl_compiles_to_spirv_and_serializes_uniforms() {
        let vs = compile_wgsl_entry_point_to_spirv(GPU_SDF_SURFACE_WGSL, "vs_main")
            .expect("sdf vs_main compiles cleanly");
        assert_eq!(vs.stage, WgslStage::Vertex);
        let fs = compile_wgsl_entry_point_to_spirv(GPU_SDF_SURFACE_WGSL, "fs_main")
            .expect("sdf fs_main compiles cleanly");
        assert_eq!(fs.stage, WgslStage::Fragment);
        assert!(!fs.words.is_empty());

        let lib = SdfLibrary::new();
        let node = SdfNode::SmoothUnion {
            a: Box::new(SdfNode::Primitive(doofusdock_core::SdfPrimitive::Circle {
                radius: 28.0,
            })),
            b: Box::new(SdfNode::Primitive(doofusdock_core::SdfPrimitive::Star {
                outer_radius: 34.0,
                inner_radius: 14.0,
                points: 5,
            })),
            k: 6.0,
        };
        let mat = doofusdock_core::builtin_procedural_materials()
            .into_iter()
            .next()
            .unwrap();
        let env = LightingEnvironment::default();
        let shadow = ProceduralShadowSpec::default();
        let rect = Rect::from_min_size(pos2(0.0, 0.0), egui::vec2(128.0, 128.0));
        let u = SdfGpuUniforms::try_from_scene(
            &node,
            &lib,
            &mat,
            &env,
            Some(&shadow),
            rect,
            1.0,
            [128.0, 128.0],
        )
        .expect("node fits GPU SDF bytecode budget");
        assert!(SdfGpuUniforms::byte_len() <= 4096);
        assert_eq!(u.to_bytes().len(), SdfGpuUniforms::byte_len());
    }

    #[test]
    fn optical_glass_and_msdf_wgsl_compile_to_spirv_and_reflection_rejects_cycles() {
        let ovs = compile_wgsl_entry_point_to_spirv(GPU_OPTICAL_GLASS_WGSL, "vs_main").unwrap();
        assert_eq!(ovs.stage, WgslStage::Vertex);
        let ofs = compile_wgsl_entry_point_to_spirv(GPU_OPTICAL_GLASS_WGSL, "fs_main").unwrap();
        assert_eq!(ofs.stage, WgslStage::Fragment);

        let mvs = compile_wgsl_entry_point_to_spirv(GPU_MSDF_ICON_WGSL, "vs_main").unwrap();
        assert_eq!(mvs.stage, WgslStage::Vertex);
        let mfs = compile_wgsl_entry_point_to_spirv(GPU_MSDF_ICON_WGSL, "fs_main").unwrap();
        assert_eq!(mfs.stage, WgslStage::Fragment);

        let ou = OpticalGlassUniforms::default();
        assert_eq!(ou.to_bytes().len(), OpticalGlassUniforms::byte_len());

        let mut reg = LiveReflectionRegistry::default();
        reg.register_surface("panel_a", 4, 4, vec![Color32::WHITE; 16])
            .unwrap();
        reg.register_surface("panel_b", 4, 4, vec![Color32::BLACK; 16])
            .unwrap();
        assert!(reg.bind_reflection("panel_a", "panel_a").is_err());
        reg.bind_reflection("panel_a", "panel_b").unwrap();
        assert!(reg.bind_reflection("panel_b", "panel_a").is_err());
    }
}
