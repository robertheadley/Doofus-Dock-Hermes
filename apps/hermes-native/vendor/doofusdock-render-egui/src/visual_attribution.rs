//! Deterministic rendering configuration and bounded visual provenance attribution (`VR-02`).
//!
//! Connects rendered UI layers back to canonical nodes, UCM component contracts,
//! `ThemeIr` materials, and `EffectActionSpec` stages without adding mandatory cost
//! or altering rendered pixel output when diagnostics are disabled.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Hard upper bound on recorded attribution entries per frame to keep diagnostic memory bounded.
pub const MAX_ATTRIBUTION_ENTRIES: usize = 4096;

/// Controlled deterministic render parameters and backend identification.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DeterministicRenderConfig {
    pub viewport_px: [u32; 2],
    pub pixels_per_point: f32,
    pub animation_time_s: f64,
    pub reduced_motion: bool,
    pub seed: u64,
    pub backend_id: String,
    pub font_family: String,
}

impl Default for DeterministicRenderConfig {
    fn default() -> Self {
        Self {
            viewport_px: [1280, 720],
            pixels_per_point: 1.0,
            animation_time_s: 0.0,
            reduced_motion: true,
            seed: 0,
            backend_id: "cpu-software".to_owned(),
            font_family: "Segoe UI".to_owned(),
        }
    }
}

impl DeterministicRenderConfig {
    /// Validate finite bounds and non-zero viewport dimensions.
    pub fn validate(&self) -> Result<(), String> {
        if self.viewport_px[0] == 0 || self.viewport_px[1] == 0 {
            return Err("DeterministicRenderConfig viewport_px dimensions must be > 0.".into());
        }
        if !self.pixels_per_point.is_finite() || self.pixels_per_point <= 0.0 {
            return Err(format!(
                "DeterministicRenderConfig pixels_per_point must be finite and > 0, got {}",
                self.pixels_per_point
            ));
        }
        if !self.animation_time_s.is_finite() || self.animation_time_s < 0.0 {
            return Err(format!(
                "DeterministicRenderConfig animation_time_s must be finite and >= 0, got {}",
                self.animation_time_s
            ));
        }
        if self.backend_id.trim().is_empty() || self.font_family.trim().is_empty() {
            return Err(
                "DeterministicRenderConfig backend_id and font_family must not be empty.".into(),
            );
        }
        Ok(())
    }

    /// Stable deterministic fingerprint string for capture provenance and cache comparison.
    pub fn environment_fingerprint(&self) -> String {
        format!(
            "v1:{os}:{arch}:{w}x{h}@{ppp:.3}:t={t:.4}:rm={rm}:seed={seed}:be={be}:font={font}",
            os = std::env::consts::OS,
            arch = std::env::consts::ARCH,
            w = self.viewport_px[0],
            h = self.viewport_px[1],
            ppp = self.pixels_per_point,
            t = self.animation_time_s,
            rm = self.reduced_motion,
            seed = self.seed,
            be = self.backend_id,
            font = self.font_family,
        )
    }
}

/// One attributed paint contribution mapping a screen-space rectangle back to
/// its authoritative semantic, theme, material, and EffectAction sources.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AttributionContribution {
    pub paint_order: usize,
    pub node_id: Option<String>,
    pub component_id: String,
    pub ucm_id: String,
    pub role: String,
    pub state_key: String,
    pub layer_id: String,
    pub anatomy_slot: String,
    pub material_id: Option<String>,
    pub effect_action_id: Option<String>,
    /// `[min_x, min_y, max_x, max_y]` in logical UI coordinates.
    pub bounds_px: [f32; 4],
    pub z_order: i32,
    pub opacity: f32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub token_refs: Vec<String>,
}

impl AttributionContribution {
    pub fn contains_point(&self, x: f32, y: f32) -> bool {
        let [x0, y0, x1, y1] = self.bounds_px;
        x >= x0 && x <= x1 && y >= y0 && y <= y1
    }

    pub fn intersects_rect(&self, rect: [f32; 4]) -> bool {
        let [ax0, ay0, ax1, ay1] = self.bounds_px;
        let [bx0, by0, bx1, by1] = rect;
        ax0 < bx1 && ax1 > bx0 && ay0 < by1 && ay1 > by0
    }
}

/// Optional bounded spatial index of rendered visual contributions (`VR-02`).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct VisualAttributionMap {
    pub render_fingerprint: Option<String>,
    pub entries: Vec<AttributionContribution>,
    pub truncated: bool,
}

impl VisualAttributionMap {
    /// Create a fresh map tagged with an optional deterministic render fingerprint.
    pub fn with_config(config: &DeterministicRenderConfig) -> Result<Self, String> {
        config.validate()?;
        Ok(Self {
            render_fingerprint: Some(config.environment_fingerprint()),
            entries: Vec::new(),
            truncated: false,
        })
    }

    /// Record a paint contribution up to `MAX_ATTRIBUTION_ENTRIES` without failing rendering.
    pub fn push(&mut self, mut entry: AttributionContribution) {
        if self.entries.len() >= MAX_ATTRIBUTION_ENTRIES {
            self.truncated = true;
            return;
        }
        entry.paint_order = self.entries.len();
        self.entries.push(entry);
    }

    fn filter_ordered(
        &self,
        pred: impl Fn(&AttributionContribution) -> bool,
    ) -> Vec<&AttributionContribution> {
        let mut hits: Vec<&AttributionContribution> =
            self.entries.iter().filter(|e| pred(e)).collect();
        hits.sort_by_key(|a| std::cmp::Reverse(a.paint_order));
        hits
    }

    /// Return all layers covering `(x, y)` ordered front-to-back (topmost painted first),
    /// preserving multi-source provenance across transparent and stacked overlays.
    pub fn contributors_at_point(&self, x: f32, y: f32) -> Vec<&AttributionContribution> {
        self.filter_ordered(|e| e.contains_point(x, y))
    }

    /// Return all layers intersecting `region_px` (`[min_x, min_y, max_x, max_y]`),
    /// ordered front-to-back.
    pub fn contributors_in_region(&self, region_px: [f32; 4]) -> Vec<&AttributionContribution> {
        self.filter_ordered(|e| e.intersects_rect(region_px))
    }

    /// Query all layers emitted for a specific `component_id`.
    pub fn entries_for_component(&self, component_id: &str) -> Vec<&AttributionContribution> {
        self.entries
            .iter()
            .filter(|e| e.component_id == component_id)
            .collect()
    }

    /// Query all layers that executed a specific `EffectActionSpec` ID.
    pub fn entries_for_effect_action(&self, action_id: &str) -> Vec<&AttributionContribution> {
        self.entries
            .iter()
            .filter(|e| e.effect_action_id.as_deref() == Some(action_id))
            .collect()
    }

    /// Distinct token references contributing to the given point.
    pub fn tokens_at_point(&self, x: f32, y: f32) -> BTreeSet<String> {
        self.contributors_at_point(x, y)
            .into_iter()
            .flat_map(|e| e.token_refs.iter().cloned())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_render_config_validates_and_fingerprints() {
        let mut cfg = DeterministicRenderConfig::default();
        cfg.validate().expect("default config valid");
        let fp1 = cfg.environment_fingerprint();
        let fp2 = cfg.environment_fingerprint();
        assert_eq!(fp1, fp2);
        assert!(fp1.contains("1280x720"));

        cfg.viewport_px = [0, 720];
        assert!(cfg.validate().is_err());
    }

    #[test]
    fn attribution_map_preserves_overlapping_sources_and_respects_bound() {
        let cfg = DeterministicRenderConfig::default();
        let mut map = VisualAttributionMap::with_config(&cfg).expect("init attribution map");
        map.push(AttributionContribution {
            paint_order: 0,
            node_id: Some("main-panel".into()),
            component_id: "panel".into(),
            ucm_id: "ui.docking.panel".into(),
            role: "group".into(),
            state_key: "normal".into(),
            layer_id: "panel-bg".into(),
            anatomy_slot: "background".into(),
            material_id: Some("mat.ir.panel-metal".into()),
            effect_action_id: None,
            bounds_px: [0.0, 0.0, 200.0, 100.0],
            z_order: 0,
            opacity: 1.0,
            token_refs: vec!["color.surface.panel".into()],
        });
        map.push(AttributionContribution {
            paint_order: 0,
            node_id: Some("main-panel".into()),
            component_id: "panel".into(),
            ucm_id: "ui.docking.panel".into(),
            role: "group".into(),
            state_key: "normal".into(),
            layer_id: "panel-effect".into(),
            anatomy_slot: "effect_overlay".into(),
            material_id: None,
            effect_action_id: Some("action.ir.surface_finish".into()),
            bounds_px: [0.0, 0.0, 200.0, 100.0],
            z_order: 2,
            opacity: 0.7,
            token_refs: vec!["metric.bevel.depth".into()],
        });

        let point_hits = map.contributors_at_point(50.0, 50.0);
        assert_eq!(point_hits.len(), 2);
        // Frontmost painted layer is returned first.
        assert_eq!(point_hits[0].layer_id, "panel-effect");
        assert_eq!(point_hits[1].layer_id, "panel-bg");
        assert_eq!(
            map.entries_for_effect_action("action.ir.surface_finish")
                .len(),
            1
        );
        assert_eq!(map.tokens_at_point(50.0, 50.0).len(), 2);

        for i in 0..(MAX_ATTRIBUTION_ENTRIES + 10) {
            map.push(AttributionContribution {
                paint_order: 0,
                node_id: None,
                component_id: format!("c-{i}"),
                ucm_id: "ui.button".into(),
                role: "button".into(),
                state_key: "normal".into(),
                layer_id: "bg".into(),
                anatomy_slot: "background".into(),
                material_id: None,
                effect_action_id: None,
                bounds_px: [0.0, 0.0, 10.0, 10.0],
                z_order: 0,
                opacity: 1.0,
                token_refs: vec![],
            });
        }
        assert!(map.truncated);
        assert_eq!(map.entries.len(), MAX_ATTRIBUTION_ENTRIES);
    }
}
