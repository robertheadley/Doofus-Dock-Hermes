//! Morph Engine extensions for procedural SDF geometry, corner geometry, smooth
//! Boolean k-blends, elevation, bevel depth, material properties, light sources,
//! and multi-layer shadows while preserving semantic component identity.

use crate::Easing;
use doofusdock_core::{
    EnvironmentLightingSpec, HeightMapSpec, LightSourceSpec, OpticalSpec, ProceduralMaterialSpec,
    ProceduralShadowSpec, ProceduralTextureLayer, ProceduralTextureSpec, SdfNode, SdfPrimitive,
    parse_hex_rgb_f32,
};
use serde::{Deserialize, Serialize};

/// Transition strategy chosen automatically from source and target SDF trees.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SdfMorphStrategy {
    DirectParameterLerp,
    SmoothBooleanBlend,
    CrossFadeFallback,
}

/// Choose the most coherent transition strategy between two SDF geometry trees.
pub fn select_morph_strategy(from: &SdfNode, to: &SdfNode) -> SdfMorphStrategy {
    match (from, to) {
        (SdfNode::Primitive(a), SdfNode::Primitive(b)) if same_primitive_variant(a, b) => {
            SdfMorphStrategy::DirectParameterLerp
        }
        (SdfNode::SmoothUnion { .. }, SdfNode::SmoothUnion { .. })
        | (SdfNode::SmoothIntersection { .. }, SdfNode::SmoothIntersection { .. })
        | (SdfNode::SmoothSubtraction { .. }, SdfNode::SmoothSubtraction { .. }) => {
            SdfMorphStrategy::DirectParameterLerp
        }
        (SdfNode::Transform { child: ca, .. }, SdfNode::Transform { child: cb, .. })
            if select_morph_strategy(ca, cb) == SdfMorphStrategy::DirectParameterLerp =>
        {
            SdfMorphStrategy::DirectParameterLerp
        }
        (SdfNode::Ref { .. }, _) | (_, SdfNode::Ref { .. }) => SdfMorphStrategy::CrossFadeFallback,
        _ => SdfMorphStrategy::SmoothBooleanBlend,
    }
}

fn same_primitive_variant(a: &SdfPrimitive, b: &SdfPrimitive) -> bool {
    matches!(
        (a, b),
        (SdfPrimitive::Circle { .. }, SdfPrimitive::Circle { .. })
            | (SdfPrimitive::Ellipse { .. }, SdfPrimitive::Ellipse { .. })
            | (SdfPrimitive::Rect { .. }, SdfPrimitive::Rect { .. })
            | (
                SdfPrimitive::RoundedRect { .. },
                SdfPrimitive::RoundedRect { .. }
            )
            | (
                SdfPrimitive::IndependentRoundedRect { .. },
                SdfPrimitive::IndependentRoundedRect { .. }
            )
            | (SdfPrimitive::Squircle { .. }, SdfPrimitive::Squircle { .. })
            | (SdfPrimitive::Capsule { .. }, SdfPrimitive::Capsule { .. })
            | (SdfPrimitive::Segment { .. }, SdfPrimitive::Segment { .. })
            | (SdfPrimitive::Ring { .. }, SdfPrimitive::Ring { .. })
            | (SdfPrimitive::Arc { .. }, SdfPrimitive::Arc { .. })
            | (SdfPrimitive::Pie { .. }, SdfPrimitive::Pie { .. })
            | (
                SdfPrimitive::RegularPolygon { .. },
                SdfPrimitive::RegularPolygon { .. }
            )
            | (SdfPrimitive::Star { .. }, SdfPrimitive::Star { .. })
    )
}

/// Complete keyframeable procedural surface state preserving semantic identity.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProceduralSurfaceSnapshot {
    pub semantic_id: String,
    pub sdf: SdfNode,
    pub elevation_px: f32,
    pub material: ProceduralMaterialSpec,
    pub light: LightSourceSpec,
    pub shadow: ProceduralShadowSpec,
}

/// Interpolator sampling coherent intermediate SDF geometry, material, light, and shadow frames.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ProceduralSurfaceMorph {
    pub from: ProceduralSurfaceSnapshot,
    pub to: ProceduralSurfaceSnapshot,
    pub easing: Easing,
    pub strategy: SdfMorphStrategy,
}

impl ProceduralSurfaceMorph {
    pub fn new(
        from: ProceduralSurfaceSnapshot,
        to: ProceduralSurfaceSnapshot,
        easing: Easing,
    ) -> Self {
        let strategy = select_morph_strategy(&from.sdf, &to.sdf);
        Self {
            from,
            to,
            easing,
            strategy,
        }
    }

    pub fn sample(&self, raw_t: f32) -> (ProceduralSurfaceSnapshot, f32) {
        self.sample_with_reduced_motion(raw_t, false)
    }

    /// Sample intermediate state, settling immediately to `to` when `reduced_motion` is true.
    pub fn sample_with_reduced_motion(
        &self,
        raw_t: f32,
        reduced_motion: bool,
    ) -> (ProceduralSurfaceSnapshot, f32) {
        if reduced_motion {
            return (self.to.clone(), 0.0);
        }
        let u = (self.easing.sample(f64::from(raw_t.clamp(0.0, 1.0))) as f32).clamp(0.0, 1.0);
        let sdf = interpolate_sdf(&self.from.sdf, &self.to.sdf, u, self.strategy);
        let elevation_px = lerpf(self.from.elevation_px, self.to.elevation_px, u);
        let material = interpolate_material(&self.from.material, &self.to.material, u);
        let light = interpolate_light(&self.from.light, &self.to.light, u);
        let shadow = interpolate_shadow(&self.from.shadow, &self.to.shadow, u);
        let crossfade_mix = if self.strategy == SdfMorphStrategy::CrossFadeFallback {
            u
        } else {
            0.0
        };
        (
            ProceduralSurfaceSnapshot {
                semantic_id: self.to.semantic_id.clone(),
                sdf,
                elevation_px,
                material,
                light,
                shadow,
            },
            crossfade_mix,
        )
    }

    /// Return a reversed morph for seamless interruption reversal.
    pub fn reversed(&self) -> Self {
        Self::new(self.to.clone(), self.from.clone(), self.easing)
    }

    /// Retarget an in-flight morph from its sampled state at `current_t` toward `new_target`.
    pub fn retarget(&self, current_t: f32, new_target: ProceduralSurfaceSnapshot) -> Self {
        let (snapshot, _) = self.sample(current_t);
        Self::new(snapshot, new_target, self.easing)
    }
}

/// Sample an intermediate `SdfNode` between `from` and `to` at `t in 0..=1`.
pub fn interpolate_sdf(
    from: &SdfNode,
    to: &SdfNode,
    t: f32,
    strategy: SdfMorphStrategy,
) -> SdfNode {
    if t <= 1e-4 {
        return from.clone();
    }
    if t >= 1.0 - 1e-4 {
        return to.clone();
    }
    if strategy == SdfMorphStrategy::DirectParameterLerp
        && let Some(lerped) = try_lerp_sdf(from, to, t)
    {
        return lerped;
    }
    if strategy == SdfMorphStrategy::SmoothBooleanBlend {
        let blend_k = (1.0 - (2.0 * t - 1.0).abs()) * 14.0 + 1.0;
        let scaled_a = SdfNode::Transform {
            child: Box::new(from.clone()),
            translate: [0.0, 0.0],
            rotate_deg: 0.0,
            scale: (1.0 - t * 0.55).max(0.25),
        };
        let scaled_b = SdfNode::Transform {
            child: Box::new(to.clone()),
            translate: [0.0, 0.0],
            rotate_deg: 0.0,
            scale: (0.45 + t * 0.55).max(0.25),
        };
        return SdfNode::SmoothUnion {
            a: Box::new(scaled_a),
            b: Box::new(scaled_b),
            k: blend_k,
        };
    }
    if t < 0.5 { from.clone() } else { to.clone() }
}

fn try_lerp_sdf(a: &SdfNode, b: &SdfNode, t: f32) -> Option<SdfNode> {
    match (a, b) {
        (SdfNode::Primitive(pa), SdfNode::Primitive(pb)) => {
            try_lerp_primitive(pa, pb, t).map(SdfNode::Primitive)
        }
        (
            SdfNode::Transform {
                child: ca,
                translate: ta,
                rotate_deg: ra,
                scale: sa,
            },
            SdfNode::Transform {
                child: cb,
                translate: tb,
                rotate_deg: rb,
                scale: sb,
            },
        ) => Some(SdfNode::Transform {
            child: Box::new(try_lerp_sdf(ca, cb, t)?),
            translate: [lerpf(ta[0], tb[0], t), lerpf(ta[1], tb[1], t)],
            rotate_deg: lerpf(*ra, *rb, t),
            scale: lerpf(*sa, *sb, t),
        }),
        (
            SdfNode::SmoothUnion {
                a: a1,
                b: b1,
                k: k1,
            },
            SdfNode::SmoothUnion {
                a: a2,
                b: b2,
                k: k2,
            },
        ) => Some(SdfNode::SmoothUnion {
            a: Box::new(try_lerp_sdf(a1, a2, t)?),
            b: Box::new(try_lerp_sdf(b1, b2, t)?),
            k: lerpf(*k1, *k2, t),
        }),
        _ => None,
    }
}

fn try_lerp_primitive(a: &SdfPrimitive, b: &SdfPrimitive, t: f32) -> Option<SdfPrimitive> {
    match (a, b) {
        (SdfPrimitive::Circle { radius: r1 }, SdfPrimitive::Circle { radius: r2 }) => {
            Some(SdfPrimitive::Circle {
                radius: lerpf(*r1, *r2, t),
            })
        }
        (SdfPrimitive::Ellipse { radii: a1 }, SdfPrimitive::Ellipse { radii: a2 }) => {
            Some(SdfPrimitive::Ellipse {
                radii: [lerpf(a1[0], a2[0], t), lerpf(a1[1], a2[1], t)],
            })
        }
        (SdfPrimitive::Rect { half_extents: a1 }, SdfPrimitive::Rect { half_extents: a2 }) => {
            Some(SdfPrimitive::Rect {
                half_extents: [lerpf(a1[0], a2[0], t), lerpf(a1[1], a2[1], t)],
            })
        }
        (
            SdfPrimitive::RoundedRect {
                half_extents: h1,
                radius: r1,
            },
            SdfPrimitive::RoundedRect {
                half_extents: h2,
                radius: r2,
            },
        ) => Some(SdfPrimitive::RoundedRect {
            half_extents: [lerpf(h1[0], h2[0], t), lerpf(h1[1], h2[1], t)],
            radius: lerpf(*r1, *r2, t),
        }),
        (
            SdfPrimitive::IndependentRoundedRect {
                half_extents: h1,
                radii: r1,
            },
            SdfPrimitive::IndependentRoundedRect {
                half_extents: h2,
                radii: r2,
            },
        ) => Some(SdfPrimitive::IndependentRoundedRect {
            half_extents: [lerpf(h1[0], h2[0], t), lerpf(h1[1], h2[1], t)],
            radii: [
                lerpf(r1[0], r2[0], t),
                lerpf(r1[1], r2[1], t),
                lerpf(r1[2], r2[2], t),
                lerpf(r1[3], r2[3], t),
            ],
        }),
        (
            SdfPrimitive::Squircle {
                half_extents: h1,
                exponent: e1,
            },
            SdfPrimitive::Squircle {
                half_extents: h2,
                exponent: e2,
            },
        ) => Some(SdfPrimitive::Squircle {
            half_extents: [lerpf(h1[0], h2[0], t), lerpf(h1[1], h2[1], t)],
            exponent: lerpf(*e1, *e2, t),
        }),
        (
            SdfPrimitive::Arc {
                radius: r1,
                start_angle_deg: s1,
                sweep_angle_deg: w1,
                thickness: th1,
            },
            SdfPrimitive::Arc {
                radius: r2,
                start_angle_deg: s2,
                sweep_angle_deg: w2,
                thickness: th2,
            },
        ) => Some(SdfPrimitive::Arc {
            radius: lerpf(*r1, *r2, t),
            start_angle_deg: lerpf(*s1, *s2, t),
            sweep_angle_deg: lerpf(*w1, *w2, t),
            thickness: lerpf(*th1, *th2, t),
        }),
        (
            SdfPrimitive::Pie {
                radius: r1,
                start_angle_deg: s1,
                sweep_angle_deg: w1,
            },
            SdfPrimitive::Pie {
                radius: r2,
                start_angle_deg: s2,
                sweep_angle_deg: w2,
            },
        ) => Some(SdfPrimitive::Pie {
            radius: lerpf(*r1, *r2, t),
            start_angle_deg: lerpf(*s1, *s2, t),
            sweep_angle_deg: lerpf(*w1, *w2, t),
        }),
        _ => None,
    }
}

pub fn interpolate_material(
    a: &ProceduralMaterialSpec,
    b: &ProceduralMaterialSpec,
    t: f32,
) -> ProceduralMaterialSpec {
    let pick_b = t >= 0.5;
    ProceduralMaterialSpec {
        id: if !pick_b { a.id.clone() } else { b.id.clone() },
        base_color: lerp_hex(&a.base_color, &b.base_color, t),
        secondary_color: match (&a.secondary_color, &b.secondary_color) {
            (Some(ca), Some(cb)) => Some(lerp_hex(ca, cb, t)),
            (Some(c), None) | (None, Some(c)) => Some(c.clone()),
            (None, None) => None,
        },
        roughness: lerpf(a.roughness, b.roughness, t).clamp(0.04, 1.0),
        metallic: lerpf(a.metallic, b.metallic, t).clamp(0.0, 1.0),
        specular_strength: lerpf(a.specular_strength, b.specular_strength, t).clamp(0.0, 1.0),
        reflectivity: lerpf(a.reflectivity, b.reflectivity, t).clamp(0.0, 1.0),
        opacity: lerpf(a.opacity, b.opacity, t).clamp(0.0, 1.0),
        emission_color: lerp_hex(&a.emission_color, &b.emission_color, t),
        emission_strength: lerpf(a.emission_strength, b.emission_strength, t).max(0.0),
        grain_intensity: lerpf(a.grain_intensity, b.grain_intensity, t).clamp(0.0, 1.0),
        grain_scale_px: lerpf(a.grain_scale_px, b.grain_scale_px, t).max(0.25),
        anisotropy: lerpf(a.anisotropy, b.anisotropy, t).clamp(0.0, 1.0),
        anisotropy_angle_deg: lerpf(a.anisotropy_angle_deg, b.anisotropy_angle_deg, t),
        bevel_width_px: lerpf(a.bevel_width_px, b.bevel_width_px, t).max(0.0),
        bevel_depth_px: lerpf(a.bevel_depth_px, b.bevel_depth_px, t).max(0.0),
        apparent_height_px: lerpf(a.apparent_height_px, b.apparent_height_px, t).max(0.0),
        normal_strength: lerpf(a.normal_strength, b.normal_strength, t),
        shading_mode: if !pick_b {
            a.shading_mode
        } else {
            b.shading_mode
        },
        shading_tier: if !pick_b {
            a.shading_tier
        } else {
            b.shading_tier
        },
        transmission: lerpf(a.transmission, b.transmission, t).clamp(0.0, 1.0),
        ior: lerpf(a.ior, b.ior, t).clamp(1.0, 3.0),
        ambient_occlusion: lerpf(a.ambient_occlusion, b.ambient_occlusion, t).clamp(0.0, 1.0),
        sheen_color: lerp_hex(&a.sheen_color, &b.sheen_color, t),
        sheen_intensity: lerpf(a.sheen_intensity, b.sheen_intensity, t).clamp(0.0, 2.0),
        sheen_roughness: lerpf(a.sheen_roughness, b.sheen_roughness, t).clamp(0.04, 1.0),
        clearcoat: lerpf(a.clearcoat, b.clearcoat, t).clamp(0.0, 1.0),
        clearcoat_roughness: lerpf(a.clearcoat_roughness, b.clearcoat_roughness, t)
            .clamp(0.04, 1.0),
        iridescence: lerpf(a.iridescence, b.iridescence, t).clamp(0.0, 1.0),
        thin_film_thickness_nm: lerpf(a.thin_film_thickness_nm, b.thin_film_thickness_nm, t)
            .clamp(60.0, 1500.0),
        absorption_color: lerp_hex(&a.absorption_color, &b.absorption_color, t),
        absorption_density: lerpf(a.absorption_density, b.absorption_density, t).clamp(0.0, 8.0),
        subsurface_color: lerp_hex(&a.subsurface_color, &b.subsurface_color, t),
        subsurface_strength: lerpf(a.subsurface_strength, b.subsurface_strength, t).clamp(0.0, 1.0),
        procedural_texture: interpolate_procedural_texture(
            a.procedural_texture.as_ref(),
            b.procedural_texture.as_ref(),
            t,
        ),
        height_map: interpolate_height_map(a.height_map.as_ref(), b.height_map.as_ref(), t),
        optical: interpolate_optical(a.optical.as_ref(), b.optical.as_ref(), t),
        reflection_source: if !pick_b {
            a.reflection_source.clone()
        } else {
            b.reflection_source.clone()
        },
        layered_coats: if !pick_b {
            a.layered_coats.clone()
        } else {
            b.layered_coats.clone()
        },
    }
}

fn interpolate_procedural_texture(
    a: Option<&ProceduralTextureSpec>,
    b: Option<&ProceduralTextureSpec>,
    t: f32,
) -> Option<ProceduralTextureSpec> {
    match (a, b) {
        (Some(ta), Some(tb)) if !ta.layers.is_empty() && !tb.layers.is_empty() => {
            let mut layers = Vec::new();
            let max_len = ta.layers.len().max(tb.layers.len());
            for i in 0..max_len {
                let la = ta.layers.get(i);
                let lb = tb.layers.get(i);
                match (la, lb) {
                    (Some(la), Some(lb)) => layers.push(ProceduralTextureLayer {
                        kind: if t < 0.5 { la.kind } else { lb.kind },
                        scale_px: lerpf(la.scale_px, lb.scale_px, t).clamp(0.25, 2048.0),
                        rotation_deg: lerpf(la.rotation_deg, lb.rotation_deg, t),
                        intensity: lerpf(la.intensity, lb.intensity, t).clamp(0.0, 2.0),
                        octaves: if t < 0.5 { la.octaves } else { lb.octaves },
                        seed: if t < 0.5 { la.seed } else { lb.seed },
                        phase: lerpf(la.phase, lb.phase, t),
                        albedo_weight: lerpf(la.albedo_weight, lb.albedo_weight, t),
                        roughness_weight: lerpf(la.roughness_weight, lb.roughness_weight, t),
                        metallic_weight: lerpf(la.metallic_weight, lb.metallic_weight, t),
                        height_weight: lerpf(la.height_weight, lb.height_weight, t),
                        secondary_color: if t < 0.5 {
                            la.secondary_color.clone()
                        } else {
                            lb.secondary_color.clone()
                        },
                    }),
                    (Some(la), None) => {
                        let mut c = la.clone();
                        c.intensity *= 1.0 - t;
                        layers.push(c);
                    }
                    (None, Some(lb)) => {
                        let mut c = lb.clone();
                        c.intensity *= t;
                        layers.push(c);
                    }
                    (None, None) => {}
                }
            }
            Some(ProceduralTextureSpec {
                coordinate_space: if t < 0.5 {
                    ta.coordinate_space
                } else {
                    tb.coordinate_space
                },
                layers,
            })
        }
        (Some(ta), None) => {
            let mut out = ta.clone();
            for l in &mut out.layers {
                l.intensity *= 1.0 - t;
            }
            Some(out)
        }
        (None, Some(tb)) => {
            let mut out = tb.clone();
            for l in &mut out.layers {
                l.intensity *= t;
            }
            Some(out)
        }
        _ => None,
    }
}

fn interpolate_height_map(
    a: Option<&HeightMapSpec>,
    b: Option<&HeightMapSpec>,
    t: f32,
) -> Option<HeightMapSpec> {
    match (a, b) {
        (Some(ha), Some(hb)) => Some(HeightMapSpec {
            kind: if t < 0.5 { ha.kind } else { hb.kind },
            strength: lerpf(ha.strength, hb.strength, t).clamp(0.0, 4.0),
            scale_px: lerpf(ha.scale_px, hb.scale_px, t).clamp(0.5, 2048.0),
            rotation_deg: lerpf(ha.rotation_deg, hb.rotation_deg, t),
            seed: if t < 0.5 { ha.seed } else { hb.seed },
            bump_height_px: lerpf(ha.bump_height_px, hb.bump_height_px, t).clamp(0.0, 32.0),
            invert: if t < 0.5 { ha.invert } else { hb.invert },
            texture_asset_id: if t < 0.5 {
                ha.texture_asset_id.clone()
            } else {
                hb.texture_asset_id.clone()
            },
            normal_map_asset_id: if t < 0.5 {
                ha.normal_map_asset_id.clone()
            } else {
                hb.normal_map_asset_id.clone()
            },
        }),
        (Some(ha), None) => {
            let mut out = ha.clone();
            out.strength *= 1.0 - t;
            Some(out)
        }
        (None, Some(hb)) => {
            let mut out = hb.clone();
            out.strength *= t;
            Some(out)
        }
        (None, None) => None,
    }
}

fn interpolate_optical(
    a: Option<&OpticalSpec>,
    b: Option<&OpticalSpec>,
    t: f32,
) -> Option<OpticalSpec> {
    match (a, b) {
        (Some(oa), Some(ob)) => Some(OpticalSpec {
            transmission: lerpf(oa.transmission, ob.transmission, t).clamp(0.0, 1.0),
            ior: lerpf(oa.ior, ob.ior, t).clamp(1.0, 2.6),
            dispersion_strength: lerpf(oa.dispersion_strength, ob.dispersion_strength, t)
                .clamp(0.0, 1.0),
            refraction_strength: lerpf(oa.refraction_strength, ob.refraction_strength, t)
                .clamp(0.0, 64.0),
            backdrop_blur_px: lerpf(oa.backdrop_blur_px, ob.backdrop_blur_px, t).clamp(0.0, 128.0),
            absorption_color: lerp_hex(&oa.absorption_color, &ob.absorption_color, t),
            absorption_density: lerpf(oa.absorption_density, ob.absorption_density, t)
                .clamp(0.0, 8.0),
            edge_highlight_strength: lerpf(
                oa.edge_highlight_strength,
                ob.edge_highlight_strength,
                t,
            )
            .clamp(0.0, 2.0),
            liquid_glass_curvature: lerpf(oa.liquid_glass_curvature, ob.liquid_glass_curvature, t)
                .clamp(0.0, 2.0),
        }),
        (Some(oa), None) => {
            let mut out = oa.clone();
            out.transmission *= 1.0 - t;
            Some(out)
        }
        (None, Some(ob)) => {
            let mut out = ob.clone();
            out.transmission *= t;
            Some(out)
        }
        (None, None) => None,
    }
}

pub fn interpolate_light(a: &LightSourceSpec, b: &LightSourceSpec, t: f32) -> LightSourceSpec {
    LightSourceSpec {
        id: b.id.clone(),
        kind: b.kind,
        azimuth_deg: lerpf(a.azimuth_deg, b.azimuth_deg, t),
        elevation_deg: lerpf(a.elevation_deg, b.elevation_deg, t),
        position_norm: match (a.position_norm, b.position_norm) {
            (Some(pa), Some(pb)) => Some([lerpf(pa[0], pb[0], t), lerpf(pa[1], pb[1], t)]),
            _ => b.position_norm.or(a.position_norm),
        },
        distance_px: lerpf(a.distance_px, b.distance_px, t),
        intensity: lerpf(a.intensity, b.intensity, t),
        color: lerp_hex(&a.color, &b.color, t),
        temperature_k: match (a.temperature_k, b.temperature_k) {
            (Some(ka), Some(kb)) => Some(lerpf(ka, kb, t)),
            _ => b.temperature_k.or(a.temperature_k),
        },
        source_radius_px: lerpf(a.source_radius_px, b.source_radius_px, t),
        diffuse_weight: lerpf(a.diffuse_weight, b.diffuse_weight, t),
        specular_weight: lerpf(a.specular_weight, b.specular_weight, t),
        spot_direction: match (a.spot_direction, b.spot_direction) {
            (Some(sa), Some(sb)) => Some([lerpf(sa[0], sb[0], t), lerpf(sa[1], sb[1], t)]),
            _ => b.spot_direction.or(a.spot_direction),
        },
        spot_inner_deg: lerpf(a.spot_inner_deg, b.spot_inner_deg, t),
        spot_outer_deg: lerpf(a.spot_outer_deg, b.spot_outer_deg, t),
        area_size_px: match (a.area_size_px, b.area_size_px) {
            (Some(aa), Some(ab)) => Some([lerpf(aa[0], ab[0], t), lerpf(aa[1], ab[1], t)]),
            _ => b.area_size_px.or(a.area_size_px),
        },
        attenuation_radius_px: lerpf(a.attenuation_radius_px, b.attenuation_radius_px, t),
        falloff_exponent: lerpf(a.falloff_exponent, b.falloff_exponent, t),
        coordinate_space: if t < 0.5 {
            a.coordinate_space
        } else {
            b.coordinate_space
        },
    }
}

/// Interpolate studio reflection environment orientation, intensity, and exposure.
pub fn interpolate_environment(
    a: &EnvironmentLightingSpec,
    b: &EnvironmentLightingSpec,
    t: f32,
) -> EnvironmentLightingSpec {
    EnvironmentLightingSpec {
        preset: if t < 0.5 { a.preset } else { b.preset },
        mode: if t < 0.5 { a.mode } else { b.mode },
        rotation_deg: lerpf(a.rotation_deg, b.rotation_deg, t),
        intensity: lerpf(a.intensity, b.intensity, t).clamp(0.0, 8.0),
        exposure: lerpf(a.exposure, b.exposure, t).clamp(-8.0, 8.0),
        ibl_asset_id: if t < 0.5 {
            a.ibl_asset_id.clone()
        } else {
            b.ibl_asset_id.clone()
        },
        fallback_preset: if t < 0.5 {
            a.fallback_preset
        } else {
            b.fallback_preset
        },
    }
}

pub fn interpolate_shadow(
    a: &ProceduralShadowSpec,
    b: &ProceduralShadowSpec,
    t: f32,
) -> ProceduralShadowSpec {
    ProceduralShadowSpec {
        layers: if t < 0.5 { a.layers } else { b.layers },
        elevation_px: lerpf(a.elevation_px, b.elevation_px, t),
        softness: lerpf(a.softness, b.softness, t),
        spread_px: lerpf(a.spread_px, b.spread_px, t),
        opacity: lerpf(a.opacity, b.opacity, t),
        color: lerp_hex(&a.color, &b.color, t),
        colored_tint_strength: lerpf(a.colored_tint_strength, b.colored_tint_strength, t),
        contact_shadow: a.contact_shadow || b.contact_shadow,
        ambient_shadow: a.ambient_shadow || b.ambient_shadow,
        inner_shadow: if t < 0.5 {
            a.inner_shadow
        } else {
            b.inner_shadow
        },
        manual_offset_px: match (a.manual_offset_px, b.manual_offset_px) {
            (Some(oa), Some(ob)) => Some([lerpf(oa[0], ob[0], t), lerpf(oa[1], ob[1], t)]),
            _ => None,
        },
    }
}

#[inline]
fn lerpf(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn lerp_hex(a: &str, b: &str, t: f32) -> String {
    let ca = parse_hex_rgb_f32(a);
    let cb = parse_hex_rgb_f32(b);
    let r = (lerpf(ca[0], cb[0], t) * 255.0).round().clamp(0.0, 255.0) as u8;
    let g = (lerpf(ca[1], cb[1], t) * 255.0).round().clamp(0.0, 255.0) as u8;
    let bl = (lerpf(ca[2], cb[2], t) * 255.0).round().clamp(0.0, 255.0) as u8;
    format!("#{r:02X}{g:02X}{bl:02X}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use doofusdock_core::SdfLibrary;

    #[test]
    fn direct_and_smooth_morph_preserve_endpoints_and_identity() {
        let lib = SdfLibrary::new();
        let a = ProceduralSurfaceSnapshot {
            semantic_id: "dial.cutoff".into(),
            sdf: SdfNode::Primitive(SdfPrimitive::RoundedRect {
                half_extents: [30.0, 30.0],
                radius: 4.0,
            }),
            elevation_px: 4.0,
            material: ProceduralMaterialSpec::default(),
            light: LightSourceSpec::default(),
            shadow: ProceduralShadowSpec::default(),
        };
        let b = ProceduralSurfaceSnapshot {
            semantic_id: "dial.cutoff".into(),
            sdf: SdfNode::Primitive(SdfPrimitive::RoundedRect {
                half_extents: [40.0, 20.0],
                radius: 16.0,
            }),
            elevation_px: 16.0,
            material: ProceduralMaterialSpec {
                bevel_depth_px: 4.0,
                ..Default::default()
            },
            light: LightSourceSpec {
                azimuth_deg: 215.0,
                ..Default::default()
            },
            shadow: ProceduralShadowSpec {
                softness: 2.0,
                ..Default::default()
            },
        };
        let morph = ProceduralSurfaceMorph::new(a.clone(), b.clone(), Easing::Smooth);
        assert_eq!(morph.strategy, SdfMorphStrategy::DirectParameterLerp);
        let (start, _) = morph.sample(0.0);
        let (mid, _) = morph.sample(0.5);
        let (end, _) = morph.sample(1.0);
        assert_eq!(start.sdf, a.sdf);
        assert_eq!(end.sdf, b.sdf);
        assert_eq!(mid.semantic_id, "dial.cutoff");
        assert!(mid.elevation_px > 5.0 && mid.elevation_px < 15.0);
        mid.sdf.validate(&lib).unwrap();

        // Mixed primitive strategy falls back to SmoothBooleanBlend cleanly
        let c = ProceduralSurfaceSnapshot {
            sdf: SdfNode::Primitive(SdfPrimitive::Star {
                outer_radius: 36.0,
                inner_radius: 16.0,
                points: 5,
            }),
            ..b
        };
        let morph2 = ProceduralSurfaceMorph::new(a, c.clone(), Easing::EaseInOut);
        assert_eq!(morph2.strategy, SdfMorphStrategy::SmoothBooleanBlend);
        let (mid2, _) = morph2.sample(0.5);
        mid2.sdf.validate(&lib).unwrap();

        let (rm, _) = morph2.sample_with_reduced_motion(0.25, true);
        assert_eq!(rm.sdf, c.sdf);
        let rev = morph.reversed();
        let (rev_end, _) = rev.sample(1.0);
        assert_eq!(rev_end.sdf, morph.from.sdf);
        let retargeted = morph.retarget(0.5, c.clone());
        let (ret_end, _) = retargeted.sample(1.0);
        assert_eq!(ret_end.sdf, c.sdf);
    }
}
