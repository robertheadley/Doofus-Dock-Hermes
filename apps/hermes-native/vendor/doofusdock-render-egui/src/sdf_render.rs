//! Resolution-independent CPU reference SDF evaluator, procedural lighting & Beautiful-Shadows
//! renderer, cached egui painter bridge, distance-field heatmap visualizer, and shape-aware
//! `WidgetAnatomySpec` interaction controller.

use doofusdock_core::{
    AnatomyPartSpec, ControlBehaviorKind, ControlRuntimeState, EquirectEnvironmentMap,
    LightingEnvironment, MsdfMode, PbrSurfaceContext, ProceduralMaterialSpec, ProceduralShadowSpec,
    ResolvedShadowLayer, SdfLibrary, SdfNode, WidgetAnatomySpec, generate_layered_shadows,
    parse_hex_rgb_f32, sample_msdf_coverage, shade_procedural_surface_pixel_with_context,
};
use egui::{Color32, ColorImage, Pos2, Rect, Sense, TextureHandle, TextureOptions, Ui, vec2};
use std::collections::{HashMap, VecDeque};
use std::hash::{Hash, Hasher};
use std::time::Instant;

const MAX_SDF_CACHE_ENTRIES: usize = 256;

/// Configurable quality tier controlling supersampling and shadow cascade density.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum SdfRenderQuality {
    Low,
    #[default]
    Medium,
    High,
    Ultra,
}

impl SdfRenderQuality {
    pub fn max_shadow_layers(self) -> usize {
        match self {
            Self::Low => 2,
            Self::Medium => 5,
            Self::High => 7,
            Self::Ultra => 10,
        }
    }

    pub fn resolution_scale(self) -> f32 {
        match self {
            Self::Low => 0.75,
            Self::Medium => 1.0,
            Self::High => 1.25,
            Self::Ultra => 1.5,
        }
    }
}

/// Active backend that produced a rendered SDF surface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SdfRenderBackend {
    WgpuZeroReadback,
    #[default]
    CpuReferenceFallback,
}

/// Per-surface evaluation timing & execution telemetry.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SdfRenderMetrics {
    pub eval_us: u64,
    pub width: u32,
    pub height: u32,
    pub backend: SdfRenderBackend,
    pub shadow_layers: usize,
    pub op_count: usize,
    pub cache_hit: bool,
}

/// Bounded texture cache for procedural SDF and composed widget anatomy surfaces.
#[derive(Default)]
pub struct SdfSurfaceCache {
    textures: HashMap<u64, (TextureHandle, SdfRenderMetrics)>,
    order: VecDeque<u64>,
    pub hits: u64,
    pub misses: u64,
    pub evictions: u64,
    pub last_eval_us: u64,
    pub active_backend: SdfRenderBackend,
    pub fallback_reasons: Vec<String>,
}

impl SdfSurfaceCache {
    pub fn estimated_bytes(&self) -> u64 {
        self.textures
            .values()
            .map(|(_, m)| u64::from(m.width) * u64::from(m.height) * 4)
            .sum()
    }

    pub fn record_fallback(&mut self, reason: impl Into<String>) {
        let r = reason.into();
        if !self.fallback_reasons.contains(&r) && self.fallback_reasons.len() < 16 {
            self.fallback_reasons.push(r);
        }
    }

    pub fn clear(&mut self) {
        self.textures.clear();
        self.order.clear();
    }

    pub fn len(&self) -> usize {
        self.textures.len()
    }

    pub fn is_empty(&self) -> bool {
        self.textures.is_empty()
    }

    pub fn get(&mut self, key: u64) -> Option<(TextureHandle, SdfRenderMetrics)> {
        if let Some((handle, metrics)) = self.textures.get(&key) {
            self.hits += 1;
            let mut m = metrics.clone();
            m.cache_hit = true;
            return Some((handle.clone(), m));
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert(
        &mut self,
        ctx: &egui::Context,
        key: u64,
        debug_name: &str,
        width: u32,
        height: u32,
        rgba: Vec<Color32>,
        mut metrics: SdfRenderMetrics,
    ) -> (TextureHandle, SdfRenderMetrics) {
        if self.textures.len() >= MAX_SDF_CACHE_ENTRIES
            && !self.textures.contains_key(&key)
            && let Some(oldest) = self.order.pop_front()
            && self.textures.remove(&oldest).is_some()
        {
            self.evictions += 1;
        }
        self.misses += 1;
        self.last_eval_us = metrics.eval_us;
        metrics.cache_hit = false;
        let handle = ctx.load_texture(
            debug_name.to_owned(),
            ColorImage::new([width as usize, height as usize], rgba),
            TextureOptions::LINEAR,
        );
        self.order.push_back(key);
        self.textures.insert(key, (handle.clone(), metrics.clone()));
        (handle, metrics)
    }
}

/// Interactive result emitted by `interact_widget_anatomy`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AnatomyInteractionResult {
    pub changed: bool,
    pub shape_hit: bool,
    pub metrics_eval_us: u64,
    pub cache_hit: bool,
}

/// Read-only application-owned RGBA buffer passed into CPU PBR/optical/reflection shading.
#[derive(Clone, Copy, Debug)]
pub struct SdfBackdropView<'a> {
    pub pixels: &'a [Color32],
    pub width: u32,
    pub height: u32,
}

impl<'a> SdfBackdropView<'a> {
    pub fn sample_uv_blurred(&self, uv: [f32; 2], blur_px: f32) -> [f32; 4] {
        if self.pixels.is_empty() || self.width == 0 || self.height == 0 {
            return [0.0; 4];
        }
        let sample_at = |u: f32, v: f32| -> [f32; 4] {
            let x =
                ((u.clamp(0.0, 1.0) * (self.width - 1) as f32).round() as u32).min(self.width - 1);
            let y = ((v.clamp(0.0, 1.0) * (self.height - 1) as f32).round() as u32)
                .min(self.height - 1);
            let [r, g, b, a] = self.pixels[(y * self.width + x) as usize].to_srgba_unmultiplied();
            [
                f32::from(r) / 255.0,
                f32::from(g) / 255.0,
                f32::from(b) / 255.0,
                f32::from(a) / 255.0,
            ]
        };
        if blur_px <= 0.75 {
            return sample_at(uv[0], uv[1]);
        }
        let du = (blur_px / self.width as f32).clamp(0.0, 0.12);
        let dv = (blur_px / self.height as f32).clamp(0.0, 0.12);
        let offsets = [
            ([0.0, 0.0], 0.28),
            ([-du, 0.0], 0.12),
            ([du, 0.0], 0.12),
            ([0.0, -dv], 0.12),
            ([0.0, dv], 0.12),
            ([-du, -dv], 0.06),
            ([du, -dv], 0.06),
            ([-du, dv], 0.06),
            ([du, dv], 0.06),
        ];
        let mut acc = [0.0; 4];
        for (off, w) in offsets {
            let c = sample_at(uv[0] + off[0], uv[1] + off[1]);
            for i in 0..4 {
                acc[i] += c[i] * w;
            }
        }
        acc
    }
}

/// Optional host-supplied context for CPU reference PBR, IBL, backdrop refraction & live reflections.
#[derive(Clone, Copy, Default)]
pub struct SdfRenderContext<'a> {
    pub ibl: Option<&'a EquirectEnvironmentMap>,
    pub backdrop: Option<SdfBackdropView<'a>>,
    pub live_reflection: Option<SdfBackdropView<'a>>,
    pub time_sec: f32,
}

/// Render a single `SdfNode` with lighting, procedural 2.5D PBR shading, and Beautiful-Shadows layers
/// into an unmultiplied `Color32` buffer of size `width x height`.
#[allow(clippy::too_many_arguments)]
pub fn render_sdf_surface_rgba(
    width: u32,
    height: u32,
    dpi_scale: f32,
    sdf: &SdfNode,
    lib: &SdfLibrary,
    mat: &ProceduralMaterialSpec,
    env: &LightingEnvironment,
    shadow: Option<&ProceduralShadowSpec>,
    quality: SdfRenderQuality,
    local_span_px: [f32; 2],
) -> Result<(Vec<Color32>, SdfRenderMetrics), String> {
    render_sdf_surface_with_context_rgba(
        width,
        height,
        dpi_scale,
        sdf,
        lib,
        mat,
        env,
        shadow,
        quality,
        local_span_px,
        SdfRenderContext::default(),
    )
}

/// Render a single `SdfNode` using full PBR, optional IBL, optical backdrop, and live reflection context.
#[allow(clippy::too_many_arguments)]
pub fn render_sdf_surface_with_context_rgba(
    width: u32,
    height: u32,
    dpi_scale: f32,
    sdf: &SdfNode,
    lib: &SdfLibrary,
    mat: &ProceduralMaterialSpec,
    env: &LightingEnvironment,
    shadow: Option<&ProceduralShadowSpec>,
    quality: SdfRenderQuality,
    local_span_px: [f32; 2],
    render_ctx: SdfRenderContext<'_>,
) -> Result<(Vec<Color32>, SdfRenderMetrics), String> {
    let start = Instant::now();
    let w = width.clamp(1, 1024);
    let h = height.clamp(1, 1024);
    let bytecode = sdf
        .compile_bytecode(lib)
        .map_err(|e| format!("SDF validation error: {e}"))?;

    let mut canvas = vec![[0.0_f32; 4]; (w * h) as usize];
    let layers: Vec<ResolvedShadowLayer> = shadow
        .map(|sh| {
            let mut l = generate_layered_shadows(env, sh, parse_hex_rgb_f32(&mat.base_color));
            l.truncate(quality.max_shadow_layers());
            l
        })
        .unwrap_or_default();

    let recessed = shadow.is_some_and(|s| s.inner_shadow || s.elevation_px < 0.0);
    let scale_x = local_span_px[0].max(1.0) / w as f32;
    let scale_y = local_span_px[1].max(1.0) / h as f32;
    let half_w = local_span_px[0] * 0.5;
    let half_h = local_span_px[1] * 0.5;
    let bounds_px = [-half_w, -half_h, half_w, half_h];
    let aa = (0.78 / dpi_scale.max(0.75)) * scale_x.max(scale_y);

    let bd_fn = |uv: [f32; 2], blur: f32| -> Option<[f32; 4]> {
        render_ctx.backdrop.map(|b| b.sample_uv_blurred(uv, blur))
    };
    let live_fn = |uv: [f32; 2], blur: f32| -> Option<[f32; 4]> {
        render_ctx
            .live_reflection
            .map(|r| r.sample_uv_blurred(uv, blur))
    };
    let pbr_ctx = PbrSurfaceContext {
        ibl: render_ctx.ibl,
        backdrop_sampler: render_ctx.backdrop.as_ref().map(|_| &bd_fn as _),
        live_reflection_sampler: render_ctx.live_reflection.as_ref().map(|_| &live_fn as _),
        time_sec: render_ctx.time_sec,
    };

    composite_sdf_layer(
        &mut canvas,
        w,
        h,
        [half_w, half_h],
        [scale_x, scale_y],
        bounds_px,
        aa,
        sdf,
        lib,
        mat,
        env,
        &layers,
        recessed,
        &pbr_ctx,
    );

    let pixels = canvas
        .into_iter()
        .map(linear_to_color32)
        .collect::<Vec<_>>();
    let metrics = SdfRenderMetrics {
        eval_us: start.elapsed().as_micros() as u64,
        width: w,
        height: h,
        backend: SdfRenderBackend::CpuReferenceFallback,
        shadow_layers: layers.len(),
        op_count: bytecode.ops.len(),
        cache_hit: false,
    };
    Ok((pixels, metrics))
}

/// Rasterize an MSDF/MTSDF icon buffer into crisp anti-aliased RGBA pixels at target size.
pub fn render_msdf_icon_rgba(
    atlas_rgba: &[[u8; 4]],
    atlas_size: [u32; 2],
    out_size: [u32; 2],
    px_range: f32,
    mode: MsdfMode,
    tint: Color32,
) -> Vec<Color32> {
    let [atlas_w, atlas_h] = atlas_size;
    let [out_w, out_h] = out_size;
    let w = out_w.clamp(1, 512);
    let h = out_h.clamp(1, 512);
    let scale = (w as f32 / atlas_w.max(1) as f32).max(h as f32 / atlas_h.max(1) as f32);
    let [tr, tg, tb, ta] = tint.to_srgba_unmultiplied();
    let mut out = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        let v = (y as f32 + 0.5) / h as f32;
        for x in 0..w {
            let u = (x as f32 + 0.5) / w as f32;
            let (cov, _) =
                sample_msdf_coverage(atlas_rgba, atlas_w, atlas_h, [u, v], px_range, scale, mode);
            let a = (f32::from(ta) * cov).round().clamp(0.0, 255.0) as u8;
            out.push(Color32::from_rgba_unmultiplied(tr, tg, tb, a));
        }
    }
    out
}

/// Composite an entire multi-part `WidgetAnatomySpec` cleanly at `state` into `width x height`.
#[allow(clippy::too_many_arguments)]
pub fn render_widget_anatomy_rgba(
    width: u32,
    height: u32,
    dpi_scale: f32,
    anatomy: &WidgetAnatomySpec,
    state: ControlRuntimeState,
    lib: &SdfLibrary,
    materials: &std::collections::BTreeMap<String, ProceduralMaterialSpec>,
    env: &LightingEnvironment,
    quality: SdfRenderQuality,
) -> Result<(Vec<Color32>, SdfRenderMetrics), String> {
    let start = Instant::now();
    let w = width.clamp(1, 1024);
    let h = height.clamp(1, 1024);
    let span = [
        anatomy.reference_size_px[0].max(16.0),
        anatomy.reference_size_px[1].max(16.0),
    ];
    let scale_x = span[0] / w as f32;
    let scale_y = span[1] / h as f32;
    let bounds_px = [-span[0] * 0.5, -span[1] * 0.5, span[0] * 0.5, span[1] * 0.5];
    let aa = (0.78 / dpi_scale.max(0.75)) * scale_x.max(scale_y);

    let mut canvas = vec![[0.0_f32; 4]; (w * h) as usize];
    let mut total_shadows = 0usize;
    let mut total_ops = 0usize;

    for part in &anatomy.parts {
        let resolved_sdf = WidgetAnatomySpec::resolve_part_sdf(part, state);
        if let Ok(bc) = resolved_sdf.compile_bytecode(lib) {
            total_ops += bc.ops.len();
        }
        let part_mat = WidgetAnatomySpec::resolve_part_material(part, materials, state);
        let part_env = WidgetAnatomySpec::resolve_part_lighting(part, env);
        let layers = resolve_part_shadows(part, state, &part_env, &part_mat, quality);
        total_shadows += layers.len();
        let recessed = part
            .shadow
            .as_ref()
            .is_some_and(|s| s.inner_shadow || s.elevation_px < 0.0)
            || part.elevation_px < 0.0;

        let pbr_ctx = PbrSurfaceContext::default();
        composite_sdf_layer(
            &mut canvas,
            w,
            h,
            [span[0] * 0.5, span[1] * 0.5],
            [scale_x, scale_y],
            bounds_px,
            aa,
            &resolved_sdf,
            lib,
            &part_mat,
            &part_env,
            &layers,
            recessed,
            &pbr_ctx,
        );
    }

    let pixels = canvas
        .into_iter()
        .map(linear_to_color32)
        .collect::<Vec<_>>();
    let metrics = SdfRenderMetrics {
        eval_us: start.elapsed().as_micros() as u64,
        width: w,
        height: h,
        backend: SdfRenderBackend::CpuReferenceFallback,
        shadow_layers: total_shadows,
        op_count: total_ops,
        cache_hit: false,
    };
    Ok((pixels, metrics))
}

/// Generate a crisp signed-distance heatmap with isoline contours and zero-boundary highlight.
pub fn render_sdf_distance_field_heatmap_rgba(
    width: u32,
    height: u32,
    sdf: &SdfNode,
    lib: &SdfLibrary,
    local_span_px: [f32; 2],
) -> Vec<Color32> {
    let w = width.clamp(1, 1024);
    let h = height.clamp(1, 1024);
    let scale_x = local_span_px[0].max(1.0) / w as f32;
    let scale_y = local_span_px[1].max(1.0) / h as f32;
    let half_w = local_span_px[0] * 0.5;
    let half_h = local_span_px[1] * 0.5;
    let mut pixels = Vec::with_capacity((w * h) as usize);

    for y in 0..h {
        let ly = (y as f32 + 0.5) * scale_y - half_h;
        for x in 0..w {
            let lx = (x as f32 + 0.5) * scale_x - half_w;
            let d = sdf.eval_at([lx, ly], lib);
            // IQ-style analytical heatmap: deep cyan/blue outside, amber/brass inside
            let base = if d > 0.0 {
                [0.14, 0.42, 0.62]
            } else {
                [0.84, 0.56, 0.22]
            };
            let fade = 1.0 - (-0.045 * d.abs()).exp();
            let ring = 0.8 + 0.2 * (d * 1.05).cos();
            let mut rgb = [
                base[0] * (1.0 - 0.55 * fade) * ring,
                base[1] * (1.0 - 0.55 * fade) * ring,
                base[2] * (1.0 - 0.55 * fade) * ring,
            ];
            let border = 1.0 - (d.abs() / 1.4).clamp(0.0, 1.0);
            for c in &mut rgb {
                *c = (*c * (1.0 - border) + border).clamp(0.0, 1.0);
            }
            pixels.push(Color32::from_rgb(
                (rgb[0] * 255.0).round() as u8,
                (rgb[1] * 255.0).round() as u8,
                (rgb[2] * 255.0).round() as u8,
            ));
        }
    }
    pixels
}

/// Paint an `SdfNode` + material + Beautiful-Shadows layer into an egui `Ui` rect using `SdfSurfaceCache`.
#[allow(clippy::too_many_arguments)]
pub fn paint_sdf_surface_cached(
    ui: &mut Ui,
    rect: Rect,
    cache: &mut SdfSurfaceCache,
    id_salt: &str,
    sdf: &SdfNode,
    lib: &SdfLibrary,
    mat: &ProceduralMaterialSpec,
    env: &LightingEnvironment,
    shadow: Option<&ProceduralShadowSpec>,
    quality: SdfRenderQuality,
    local_span_px: [f32; 2],
) -> Result<SdfRenderMetrics, String> {
    if !rect.is_positive() {
        return Ok(SdfRenderMetrics::default());
    }
    let dpi = ui.ctx().pixels_per_point().max(1.0);
    let qs = quality.resolution_scale();
    let tex_w = ((rect.width() * dpi * qs).ceil() as u32).clamp(16, 640);
    let tex_h = ((rect.height() * dpi * qs).ceil() as u32).clamp(16, 640);
    let key = compute_surface_cache_key(
        id_salt,
        tex_w,
        tex_h,
        sdf,
        mat,
        env,
        shadow,
        quality,
        local_span_px,
    );
    let (handle, metrics) = if let Some(hit) = cache.get(key) {
        hit
    } else {
        let (rgba, m) = render_sdf_surface_rgba(
            tex_w,
            tex_h,
            dpi * qs,
            sdf,
            lib,
            mat,
            env,
            shadow,
            quality,
            local_span_px,
        )?;
        cache.insert(
            ui.ctx(),
            key,
            &format!("doofus-sdf-{id_salt}"),
            tex_w,
            tex_h,
            rgba,
            m,
        )
    };
    ui.painter().image(
        handle.id(),
        rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
    cache.active_backend = SdfRenderBackend::CpuReferenceFallback;
    Ok(metrics)
}

/// Dispatch an SDF surface automatically to zero-readback WGPU when enabled & GPU-supported,
/// falling back transparently to the cached deterministic CPU reference renderer otherwise.
#[allow(clippy::too_many_arguments)]
pub fn paint_sdf_surface_auto(
    ui: &mut Ui,
    rect: Rect,
    cache: &mut SdfSurfaceCache,
    id_salt: &str,
    sdf: &SdfNode,
    lib: &SdfLibrary,
    mat: &ProceduralMaterialSpec,
    env: &LightingEnvironment,
    shadow: Option<&ProceduralShadowSpec>,
    quality: SdfRenderQuality,
    local_span_px: [f32; 2],
    wgpu_enabled: bool,
) -> Result<SdfRenderMetrics, String> {
    #[cfg(feature = "wgpu-compositor")]
    if wgpu_enabled
        && mat.optical.is_none()
        && mat.procedural_texture.is_none()
        && mat.height_map.is_none()
        && mat.reflection_source.is_none()
    {
        let dpi = ui.ctx().pixels_per_point().max(1.0);
        if let Some(uniforms) = crate::wgpu_compositor::SdfGpuUniforms::try_from_scene(
            sdf,
            lib,
            mat,
            env,
            shadow,
            rect,
            dpi,
            local_span_px,
        ) {
            let op_cnt = uniforms.op_meta[0] as usize;
            let sh_cnt = uniforms.aniso_params[3] as usize;
            crate::wgpu_compositor::paint_gpu_sdf_surface(ui.painter(), rect, uniforms);
            cache.active_backend = SdfRenderBackend::WgpuZeroReadback;
            return Ok(SdfRenderMetrics {
                eval_us: 0,
                width: (rect.width() * dpi).round() as u32,
                height: (rect.height() * dpi).round() as u32,
                backend: SdfRenderBackend::WgpuZeroReadback,
                shadow_layers: sh_cnt,
                op_count: op_cnt,
                cache_hit: false,
            });
        } else {
            cache.record_fallback("SDF tree uses CPU-only primitive or >64 ops");
        }
    }
    #[cfg(not(feature = "wgpu-compositor"))]
    let _ = wgpu_enabled;
    if !wgpu_enabled {
        cache.record_fallback("WGPU compositor disabled or running software/headless host");
    }
    paint_sdf_surface_cached(
        ui,
        rect,
        cache,
        id_salt,
        sdf,
        lib,
        mat,
        env,
        shadow,
        quality,
        local_span_px,
    )
}

/// Render and interactively drive a data-driven `WidgetAnatomySpec` inside `rect` using shape-aware hit testing.
#[allow(clippy::too_many_arguments)]
pub fn interact_widget_anatomy(
    ui: &mut Ui,
    rect: Rect,
    id_salt: &str,
    anatomy: &WidgetAnatomySpec,
    state: &mut ControlRuntimeState,
    cache: &mut SdfSurfaceCache,
    lib: &SdfLibrary,
    materials: &std::collections::BTreeMap<String, ProceduralMaterialSpec>,
    env: &LightingEnvironment,
    quality: SdfRenderQuality,
) -> Result<AnatomyInteractionResult, String> {
    if !rect.is_positive() {
        return Ok(AnatomyInteractionResult::default());
    }
    let id = ui.make_persistent_id((id_salt, &anatomy.id));
    let sense = match anatomy.behavior {
        ControlBehaviorKind::RotaryKnob | ControlBehaviorKind::Slider => Sense::click_and_drag(),
        _ => Sense::click(),
    };
    let resp = ui.interact(rect, id, sense);

    let span_x = anatomy.reference_size_px[0].max(16.0);
    let span_y = anatomy.reference_size_px[1].max(16.0);
    let to_local = |ptr: Pos2| -> [f32; 2] {
        [
            ((ptr.x - rect.center().x) / rect.width().max(1.0)) * span_x,
            ((ptr.y - rect.center().y) / rect.height().max(1.0)) * span_y,
        ]
    };

    let shape_hit = resp
        .hover_pos()
        .or_else(|| resp.interact_pointer_pos())
        .is_some_and(|p| anatomy.hit_test(to_local(p), *state, lib));
    state.hovered = shape_hit;

    let mut changed = false;
    match anatomy.behavior {
        ControlBehaviorKind::Button => {
            state.pressed = resp.is_pointer_button_down_on() && shape_hit;
            if resp.clicked() && shape_hit {
                state.selected = !state.selected;
                changed = true;
            }
        }
        ControlBehaviorKind::Toggle | ControlBehaviorKind::PianoKey => {
            state.pressed = resp.is_pointer_button_down_on() && shape_hit;
            if resp.clicked() && shape_hit {
                state.selected = !state.selected;
                state.value = if state.selected { 1.0 } else { 0.0 };
                changed = true;
            }
        }
        ControlBehaviorKind::RotaryKnob => {
            state.pressed = resp.dragged();
            if resp.dragged() {
                let delta = -resp.drag_delta().y / (rect.height().max(32.0) * 1.15);
                let next = (state.value + delta).clamp(0.0, 1.0);
                if (next - state.value).abs() > 1e-4 {
                    state.value = next;
                    changed = true;
                }
            }
        }
        ControlBehaviorKind::Slider => {
            state.pressed = resp.dragged() || resp.is_pointer_button_down_on();
            if (resp.dragged() || resp.clicked())
                && let Some(ptr) = resp.interact_pointer_pos()
            {
                let lp = to_local(ptr);
                let next = ((lp[0] + span_x * 0.32) / (span_x * 0.64)).clamp(0.0, 1.0);
                if (next - state.value).abs() > 1e-4 {
                    state.value = next;
                    changed = true;
                }
            }
        }
        ControlBehaviorKind::Gauge
        | ControlBehaviorKind::RecessedDisplay
        | ControlBehaviorKind::WindowFrame => {}
    }

    let dpi = ui.ctx().pixels_per_point().max(1.0);
    let qs = quality.resolution_scale();
    let tex_w = ((rect.width() * dpi * qs).ceil() as u32).clamp(16, 640);
    let tex_h = ((rect.height() * dpi * qs).ceil() as u32).clamp(16, 640);
    let key = compute_anatomy_cache_key(id_salt, tex_w, tex_h, anatomy, *state, env, quality);
    let (handle, metrics) = if let Some(hit) = cache.get(key) {
        hit
    } else {
        let (rgba, m) = render_widget_anatomy_rgba(
            tex_w,
            tex_h,
            dpi * qs,
            anatomy,
            *state,
            lib,
            materials,
            env,
            quality,
        )?;
        cache.insert(
            ui.ctx(),
            key,
            &format!("doofus-anat-{id_salt}-{}", anatomy.id),
            tex_w,
            tex_h,
            rgba,
            m,
        )
    };
    ui.painter().image(
        handle.id(),
        rect,
        Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );

    if state.focused {
        ui.painter().rect_stroke(
            rect.expand(1.0),
            4.0,
            egui::Stroke::new(1.2, Color32::from_rgb(245, 180, 68)),
            egui::StrokeKind::Outside,
        );
    }
    if shape_hit
        && matches!(
            anatomy.behavior,
            ControlBehaviorKind::RotaryKnob | ControlBehaviorKind::Slider
        )
    {
        ui.painter().text(
            rect.center_bottom() + vec2(0.0, 2.0),
            egui::Align2::CENTER_TOP,
            format!("{:.0}%", state.value * 100.0),
            egui::FontId::monospace(9.5),
            Color32::from_rgb(205, 214, 226),
        );
    }

    Ok(AnatomyInteractionResult {
        changed,
        shape_hit,
        metrics_eval_us: metrics.eval_us,
        cache_hit: metrics.cache_hit,
    })
}

fn resolve_part_shadows(
    part: &AnatomyPartSpec,
    state: ControlRuntimeState,
    env: &LightingEnvironment,
    mat: &ProceduralMaterialSpec,
    quality: SdfRenderQuality,
) -> Vec<ResolvedShadowLayer> {
    let Some(mut sh) = part.shadow.clone() else {
        return Vec::new();
    };
    if state.pressed && !sh.inner_shadow && sh.elevation_px > 0.0 {
        sh.elevation_px =
            (sh.elevation_px + part.state_transform.pressed_elevation_delta_px).max(1.0);
    }
    let mut layers = generate_layered_shadows(env, &sh, parse_hex_rgb_f32(&mat.base_color));
    layers.truncate(quality.max_shadow_layers());
    layers
}

#[allow(clippy::too_many_arguments)]
fn composite_sdf_layer(
    canvas: &mut [[f32; 4]],
    w: u32,
    h: u32,
    half_span: [f32; 2],
    scale: [f32; 2],
    bounds_px: [f32; 4],
    aa: f32,
    sdf: &SdfNode,
    lib: &SdfLibrary,
    mat: &ProceduralMaterialSpec,
    env: &LightingEnvironment,
    layers: &[ResolvedShadowLayer],
    recessed: bool,
    pbr_ctx: &PbrSurfaceContext<'_>,
) {
    let outer_layers: Vec<&ResolvedShadowLayer> = layers.iter().filter(|l| !l.inset).collect();
    let inner_layers: Vec<&ResolvedShadowLayer> = layers.iter().filter(|l| l.inset).collect();

    for y in 0..h {
        let ly = (y as f32 + 0.5) * scale[1] - half_span[1];
        for x in 0..w {
            let lx = (x as f32 + 0.5) * scale[0] - half_span[0];
            let idx = (y * w + x) as usize;

            // 1. Outer Beautiful-Shadows layers derived directly from shifted SDF
            for sh in &outer_layers {
                let d_sh = sdf.eval_at([lx - sh.offset_px[0], ly - sh.offset_px[1]], lib);
                let eff = (d_sh - sh.spread_px).max(0.0);
                let sigma = (sh.blur_px * 0.55).max(0.6);
                let fade = (-(eff * eff) / (2.0 * sigma * sigma)).exp();
                let a = (sh.opacity * fade).clamp(0.0, 1.0);
                if a > 1e-3 {
                    canvas[idx] = over_rgba(
                        canvas[idx],
                        [sh.color_rgba[0], sh.color_rgba[1], sh.color_rgba[2], a],
                    );
                }
            }

            // 2. Interior surface coverage & 2.5D bevel normal + procedural shading
            let d = sdf.eval_at([lx, ly], lib);
            let cov = smoothstep(aa, -aa, d);
            if cov > 1e-3 {
                let normal = sdf.eval_surface_normal(
                    [lx, ly],
                    mat.bevel_width_px,
                    mat.bevel_depth_px,
                    recessed,
                    lib,
                );
                let mut col = shade_procedural_surface_pixel_with_context(
                    [lx, ly],
                    bounds_px,
                    d,
                    normal,
                    mat,
                    env,
                    recessed,
                    pbr_ctx,
                );

                // 3. Recessed interior cavity shadows from shifted SDF
                for sh in &inner_layers {
                    let d_shift = sdf.eval_at([lx + sh.offset_px[0], ly + sh.offset_px[1]], lib);
                    let boundary_dist = ((-d).min((-d_shift).max(0.0))).max(0.0);
                    let blur = sh.blur_px.max(1.5);
                    let recess = (1.0 - (boundary_dist / blur).clamp(0.0, 1.0)).powf(1.5);
                    let mix_a = (sh.opacity * recess).clamp(0.0, 0.9);
                    col[0] = col[0] * (1.0 - mix_a) + sh.color_rgba[0] * mix_a;
                    col[1] = col[1] * (1.0 - mix_a) + sh.color_rgba[1] * mix_a;
                    col[2] = col[2] * (1.0 - mix_a) + sh.color_rgba[2] * mix_a;
                }

                col[3] = (col[3] * cov).clamp(0.0, 1.0);
                canvas[idx] = over_rgba(canvas[idx], col);
            }
        }
    }
}

#[inline]
fn over_rgba(dst: [f32; 4], src: [f32; 4]) -> [f32; 4] {
    let sa = src[3].clamp(0.0, 1.0);
    let da = dst[3].clamp(0.0, 1.0);
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 1e-5 {
        return [0.0; 4];
    }
    [
        (src[0] * sa + dst[0] * da * (1.0 - sa)) / out_a,
        (src[1] * sa + dst[1] * da * (1.0 - sa)) / out_a,
        (src[2] * sa + dst[2] * da * (1.0 - sa)) / out_a,
        out_a,
    ]
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn linear_to_color32(c: [f32; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied(
        (c[0].clamp(0.0, 1.0) * 255.0).round() as u8,
        (c[1].clamp(0.0, 1.0) * 255.0).round() as u8,
        (c[2].clamp(0.0, 1.0) * 255.0).round() as u8,
        (c[3].clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

#[allow(clippy::too_many_arguments)]
fn compute_surface_cache_key(
    id_salt: &str,
    w: u32,
    h: u32,
    sdf: &SdfNode,
    mat: &ProceduralMaterialSpec,
    env: &LightingEnvironment,
    shadow: Option<&ProceduralShadowSpec>,
    quality: SdfRenderQuality,
    span: [f32; 2],
) -> u64 {
    let mut hsh = std::collections::hash_map::DefaultHasher::new();
    id_salt.hash(&mut hsh);
    (w, h, quality, span[0].to_bits(), span[1].to_bits()).hash(&mut hsh);
    if let Ok(js) = serde_json::to_string(&(sdf, mat, env, shadow)) {
        js.hash(&mut hsh);
    }
    hsh.finish()
}

fn compute_anatomy_cache_key(
    id_salt: &str,
    w: u32,
    h: u32,
    anatomy: &WidgetAnatomySpec,
    state: ControlRuntimeState,
    env: &LightingEnvironment,
    quality: SdfRenderQuality,
) -> u64 {
    let mut hsh = std::collections::hash_map::DefaultHasher::new();
    id_salt.hash(&mut hsh);
    (
        w,
        h,
        quality,
        anatomy.id.as_str(),
        (state.value * 200.0).round() as i32,
        state.hovered,
        state.pressed,
        state.focused,
        state.disabled,
        state.selected,
    )
        .hash(&mut hsh);
    if let Ok(js) = serde_json::to_string(&(anatomy, env)) {
        js.hash(&mut hsh);
    }
    hsh.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use doofusdock_core::{SdfPrimitive, builtin_procedural_materials, builtin_widget_anatomies};
    use std::collections::BTreeMap;

    #[test]
    fn renders_sdf_surface_heatmap_and_all_eight_anatomies_cleanly() {
        let lib = SdfLibrary::new();
        let env = LightingEnvironment::default();
        let mat = builtin_procedural_materials().into_iter().next().unwrap();
        let sdf = SdfNode::Primitive(SdfPrimitive::Star {
            outer_radius: 42.0,
            inner_radius: 19.0,
            points: 5,
        });
        let shadow = ProceduralShadowSpec::default();
        let (px, metrics) = render_sdf_surface_rgba(
            128,
            128,
            1.0,
            &sdf,
            &lib,
            &mat,
            &env,
            Some(&shadow),
            SdfRenderQuality::Medium,
            [128.0, 128.0],
        )
        .unwrap();
        assert_eq!(px.len(), 128 * 128);
        assert!(metrics.shadow_layers >= 4);
        assert!(px[(64 * 128 + 64) as usize].a() > 200);

        let heat = render_sdf_distance_field_heatmap_rgba(64, 64, &sdf, &lib, [128.0, 128.0]);
        assert_eq!(heat.len(), 64 * 64);

        let mats: BTreeMap<String, ProceduralMaterialSpec> = builtin_procedural_materials()
            .into_iter()
            .map(|m| (m.id.clone(), m))
            .collect();
        for anat in builtin_widget_anatomies() {
            let (buf, am) = render_widget_anatomy_rgba(
                96,
                96,
                1.0,
                &anat,
                ControlRuntimeState::default(),
                &lib,
                &mats,
                &env,
                SdfRenderQuality::Medium,
            )
            .unwrap();
            assert_eq!(buf.len(), 96 * 96);
            assert!(am.op_count > 0);
        }
    }

    #[test]
    fn shape_aware_hit_testing_and_surface_cache_telemetry_work_deterministically() {
        let lib = SdfLibrary::new();
        let ring = SdfNode::Primitive(SdfPrimitive::Ring {
            radius: 30.0,
            thickness: 6.0,
        });
        assert!(!ring.hit_test([0.0, 0.0], 0.5, &lib));
        assert!(ring.hit_test([30.0, 0.0], 0.5, &lib));

        let ctx = egui::Context::default();
        let mat = builtin_procedural_materials().into_iter().next().unwrap();
        let env = LightingEnvironment::default();
        let sh = ProceduralShadowSpec::default();
        let mut cache = SdfSurfaceCache::default();
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(96.0, 96.0));
        let mut hit_first = None;
        let mut hit_second = None;
        for pass in 0..2 {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                let m = paint_sdf_surface_cached(
                    ui,
                    rect,
                    &mut cache,
                    "ring_test",
                    &ring,
                    &lib,
                    &mat,
                    &env,
                    Some(&sh),
                    SdfRenderQuality::Medium,
                    [96.0, 96.0],
                )
                .unwrap();
                if pass == 0 {
                    hit_first = Some(m.cache_hit);
                } else {
                    hit_second = Some(m.cache_hit);
                }
            });
            out.textures_delta.clear();
        }
        assert_eq!(hit_first, Some(false));
        assert_eq!(hit_second, Some(true));
        assert_eq!(cache.misses, 1);
        assert_eq!(cache.hits, 1);
        assert!(cache.estimated_bytes() > 0);
    }

    #[test]
    fn pbr_materials_optical_refraction_and_msdf_icons_render_distinctly() {
        let lib = SdfLibrary::new();
        let env = LightingEnvironment::default();
        let rect_sdf = SdfNode::Primitive(SdfPrimitive::RoundedRect {
            half_extents: [26.0, 26.0],
            radius: 6.0,
        });

        let mats: BTreeMap<String, ProceduralMaterialSpec> = builtin_procedural_materials()
            .into_iter()
            .map(|m| (m.id.clone(), m))
            .collect();
        let chrome = mats.get("chrome").unwrap();
        let rubber = mats.get("rubber").unwrap();
        let satin = mats.get("satin").unwrap();
        let irid = mats.get("iridescent_metal").unwrap();

        let (px_chrome, _) = render_sdf_surface_rgba(
            64,
            64,
            1.0,
            &rect_sdf,
            &lib,
            chrome,
            &env,
            None,
            SdfRenderQuality::Medium,
            [64.0, 64.0],
        )
        .unwrap();
        let (px_rubber, _) = render_sdf_surface_rgba(
            64,
            64,
            1.0,
            &rect_sdf,
            &lib,
            rubber,
            &env,
            None,
            SdfRenderQuality::Medium,
            [64.0, 64.0],
        )
        .unwrap();
        let (px_satin, _) = render_sdf_surface_rgba(
            64,
            64,
            1.0,
            &rect_sdf,
            &lib,
            satin,
            &env,
            None,
            SdfRenderQuality::Medium,
            [64.0, 64.0],
        )
        .unwrap();
        let (px_irid, _) = render_sdf_surface_rgba(
            64,
            64,
            1.0,
            &rect_sdf,
            &lib,
            irid,
            &env,
            None,
            SdfRenderQuality::Medium,
            [64.0, 64.0],
        )
        .unwrap();

        assert_ne!(px_chrome[32 * 64 + 32], px_rubber[32 * 64 + 32]);
        assert_ne!(px_satin[32 * 64 + 32], px_irid[32 * 64 + 32]);

        // Optical glass refraction with and without live backdrop
        let glass = mats.get("clear_glass").unwrap();
        let bd_pixels = vec![Color32::from_rgb(240, 90, 30); 64 * 64];
        let (px_glass_fallback, _) = render_sdf_surface_with_context_rgba(
            64,
            64,
            1.0,
            &rect_sdf,
            &lib,
            glass,
            &env,
            None,
            SdfRenderQuality::Medium,
            [64.0, 64.0],
            SdfRenderContext::default(),
        )
        .unwrap();
        let (px_glass_bd, _) = render_sdf_surface_with_context_rgba(
            64,
            64,
            1.0,
            &rect_sdf,
            &lib,
            glass,
            &env,
            None,
            SdfRenderQuality::Medium,
            [64.0, 64.0],
            SdfRenderContext {
                backdrop: Some(SdfBackdropView {
                    pixels: &bd_pixels,
                    width: 64,
                    height: 64,
                }),
                ..Default::default()
            },
        )
        .unwrap();
        assert_ne!(px_glass_fallback[32 * 64 + 32], px_glass_bd[32 * 64 + 32]);
        assert!(px_glass_bd[32 * 64 + 32].r() > px_glass_bd[32 * 64 + 32].b());

        // MSDF sharp icon rasterization
        let msdf_buf = doofusdock_core::generate_procedural_msdf_icon_rgba(
            doofusdock_core::ProceduralMsdfIcon::PlayTriangle,
            32,
            4.0,
        );
        let icon = render_msdf_icon_rgba(
            &msdf_buf,
            [32, 32],
            [64, 64],
            4.0,
            MsdfMode::Mtsdf,
            Color32::WHITE,
        );
        assert_eq!(icon.len(), 64 * 64);
        assert!(icon[32 * 64 + 28].a() > 200);
    }
}
