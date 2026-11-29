//! Opt-in, bounded velocity-aware motion blur sampling for animated panel layouts.
//!
//! Disabled by default, suppressed immediately when `reduced_motion` is true,
//! strictly clamped to bounded sample counts and smear radii, and purely derived
//! from transient presentation bounds (never mutating `LayoutDocument`).

use crate::{Box2, Morph, Snapshot};
use doofusdock_core::PanelId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const MAX_MOTION_BLUR_RADIUS_PX: f64 = 64.0;
pub const MAX_MOTION_BLUR_SAMPLES: usize = 9;
pub const MAX_TRACKED_BLUR_PANELS: usize = 512;

/// Bounded configuration for optional panel velocity motion blur.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MotionBlurConfig {
    pub enabled: bool,
    pub reduced_motion: bool,
    pub shutter_angle_ratio: f64,
    pub velocity_threshold_px_per_sec: f64,
    pub max_blur_radius_px: f64,
    pub max_samples: usize,
}

impl Default for MotionBlurConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            reduced_motion: false,
            shutter_angle_ratio: 0.5,
            velocity_threshold_px_per_sec: 180.0,
            max_blur_radius_px: 24.0,
            max_samples: 5,
        }
    }
}

impl MotionBlurConfig {
    pub fn validate(&self) -> Result<(), String> {
        if !self.shutter_angle_ratio.is_finite() || !(0.0..=1.0).contains(&self.shutter_angle_ratio)
        {
            return Err("shutter_angle_ratio must be finite within 0.0..=1.0.".into());
        }
        if !self.velocity_threshold_px_per_sec.is_finite()
            || self.velocity_threshold_px_per_sec < 0.0
        {
            return Err("velocity_threshold_px_per_sec must be finite and non-negative.".into());
        }
        if !self.max_blur_radius_px.is_finite()
            || !(0.0..=MAX_MOTION_BLUR_RADIUS_PX).contains(&self.max_blur_radius_px)
        {
            return Err(format!(
                "max_blur_radius_px must be within 0.0..={MAX_MOTION_BLUR_RADIUS_PX}."
            ));
        }
        if self.max_samples == 0 || self.max_samples > MAX_MOTION_BLUR_SAMPLES {
            return Err(format!(
                "max_samples must be within 1..={MAX_MOTION_BLUR_SAMPLES}."
            ));
        }
        Ok(())
    }
}

/// One spatial sample tap relative to the panel's current live rectangle.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MotionBlurTap {
    pub offset_x: f64,
    pub offset_y: f64,
    pub weight: f64,
}

/// Computed per-panel velocity and normalized blur taps for one frame.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MotionBlurSample {
    pub active: bool,
    pub velocity_x: f64,
    pub velocity_y: f64,
    pub speed_px_per_sec: f64,
    pub smear_x: f64,
    pub smear_y: f64,
    pub taps: Vec<MotionBlurTap>,
}

/// Deterministically sample velocity-aware motion blur from previous and current panel bounds.
pub fn sample_velocity_blur(
    prev: Box2,
    curr: Box2,
    dt_secs: f64,
    config: &MotionBlurConfig,
) -> Result<MotionBlurSample, String> {
    config.validate()?;
    if !prev.valid() || !curr.valid() {
        return Err("Motion blur bounds must be valid finite Box2 rectangles.".into());
    }
    if !dt_secs.is_finite() || dt_secs <= 0.0 {
        return Err("Motion blur dt_secs must be finite and positive.".into());
    }

    let prev_cx = prev.x + prev.w * 0.5;
    let prev_cy = prev.y + prev.h * 0.5;
    let curr_cx = curr.x + curr.w * 0.5;
    let curr_cy = curr.y + curr.h * 0.5;

    let dx = curr_cx - prev_cx;
    let dy = curr_cy - prev_cy;
    let vx = dx / dt_secs;
    let vy = dy / dt_secs;
    let speed = vx.hypot(vy);

    let suppressed = !config.enabled
        || config.reduced_motion
        || speed < config.velocity_threshold_px_per_sec
        || config.shutter_angle_ratio == 0.0
        || config.max_blur_radius_px == 0.0
        || config.max_samples <= 1
        || speed == 0.0;

    if suppressed {
        return Ok(MotionBlurSample {
            active: false,
            velocity_x: vx,
            velocity_y: vy,
            speed_px_per_sec: speed,
            smear_x: 0.0,
            smear_y: 0.0,
            taps: vec![MotionBlurTap {
                offset_x: 0.0,
                offset_y: 0.0,
                weight: 1.0,
            }],
        });
    }

    let smear_mag = (speed * dt_secs * config.shutter_angle_ratio).min(config.max_blur_radius_px);
    let ux = vx / speed;
    let uy = vy / speed;
    let smear_x = ux * smear_mag;
    let smear_y = uy * smear_mag;

    let n = config.max_samples;
    let mut raw_weights = Vec::with_capacity(n);
    let mut weight_sum = 0.0_f64;
    for i in 0..n {
        // Linear ramp peaking on the final (live `t = 0`) frame.
        let w = (i + 1) as f64;
        raw_weights.push(w);
        weight_sum += w;
    }

    let mut taps = Vec::with_capacity(n);
    let denom = (n - 1) as f64;
    for (i, w) in raw_weights.into_iter().enumerate() {
        let trail_frac = (denom - i as f64) / denom;
        taps.push(MotionBlurTap {
            offset_x: -smear_x * trail_frac,
            offset_y: -smear_y * trail_frac,
            weight: w / weight_sum,
        });
    }

    Ok(MotionBlurSample {
        active: true,
        velocity_x: vx,
        velocity_y: vy,
        speed_px_per_sec: speed,
        smear_x,
        smear_y,
        taps,
    })
}

/// Bounded multi-frame velocity tracker across consecutive `Snapshot` frames.
#[derive(Clone, Debug, Default)]
pub struct PanelVelocityTracker {
    previous_bounds: BTreeMap<PanelId, Box2>,
}

impl PanelVelocityTracker {
    pub fn reset(&mut self) {
        self.previous_bounds.clear();
    }

    pub fn tracked_panel_count(&self) -> usize {
        self.previous_bounds.len()
    }

    pub fn sample_snapshot(
        &mut self,
        snapshot: &Snapshot,
        dt_secs: f64,
        config: &MotionBlurConfig,
    ) -> Result<BTreeMap<PanelId, MotionBlurSample>, String> {
        config.validate()?;
        if !dt_secs.is_finite() || dt_secs <= 0.0 {
            return Err("Motion blur dt_secs must be finite and positive.".into());
        }

        let mut samples = BTreeMap::new();
        for (id, visual) in snapshot.panels.iter().take(MAX_TRACKED_BLUR_PANELS) {
            if !visual.bounds.valid() {
                continue;
            }
            let prev = self
                .previous_bounds
                .get(id)
                .copied()
                .unwrap_or(visual.bounds);
            let sample = sample_velocity_blur(prev, visual.bounds, dt_secs, config)?;
            samples.insert(id.clone(), sample);
        }

        self.previous_bounds.clear();
        for (id, visual) in snapshot.panels.iter().take(MAX_TRACKED_BLUR_PANELS) {
            if visual.bounds.valid() {
                self.previous_bounds.insert(id.clone(), visual.bounds);
            }
        }
        Ok(samples)
    }
}

/// Statelessly compute velocity motion blur directly from an active `Morph` curve.
pub fn sample_morph_motion_blur(
    morph: &Morph,
    time: f64,
    dt_secs: f64,
    config: &MotionBlurConfig,
) -> Result<BTreeMap<PanelId, MotionBlurSample>, String> {
    config.validate()?;
    if !time.is_finite() || !dt_secs.is_finite() || dt_secs <= 0.0 {
        return Err("time and dt_secs must be finite with dt_secs > 0.0.".into());
    }
    let prev_snap = morph.sample((time - dt_secs).max(0.0))?;
    let curr_snap = morph.sample(time)?;
    let mut out = BTreeMap::new();
    for (id, curr_vis) in curr_snap.panels.iter().take(MAX_TRACKED_BLUR_PANELS) {
        if !curr_vis.bounds.valid() {
            continue;
        }
        let prev_bounds = prev_snap
            .panels
            .get(id)
            .map(|v| v.bounds)
            .filter(|b| b.valid())
            .unwrap_or(curr_vis.bounds);
        out.insert(
            id.clone(),
            sample_velocity_blur(prev_bounds, curr_vis.bounds, dt_secs, config)?,
        );
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Easing, Visual};

    fn box_at(x: f64, y: f64) -> Box2 {
        Box2 {
            x,
            y,
            w: 200.0,
            h: 120.0,
        }
    }

    #[test]
    fn disabled_and_reduced_motion_always_suppress_blur() {
        let prev = box_at(0.0, 0.0);
        let curr = box_at(40.0, 0.0);

        let default_cfg = MotionBlurConfig::default();
        assert!(!default_cfg.enabled);
        let disabled = sample_velocity_blur(prev, curr, 1.0 / 60.0, &default_cfg).unwrap();
        assert!(!disabled.active);
        assert_eq!(disabled.taps.len(), 1);
        assert!((disabled.taps[0].weight - 1.0).abs() < 1e-12);

        let reduced_cfg = MotionBlurConfig {
            enabled: true,
            reduced_motion: true,
            ..MotionBlurConfig::default()
        };
        let reduced = sample_velocity_blur(prev, curr, 1.0 / 60.0, &reduced_cfg).unwrap();
        assert!(!reduced.active);
        assert_eq!(reduced.taps.len(), 1);
    }

    #[test]
    fn high_velocity_blur_clamps_radius_and_normalizes_weights() {
        let cfg = MotionBlurConfig {
            enabled: true,
            reduced_motion: false,
            shutter_angle_ratio: 0.5,
            velocity_threshold_px_per_sec: 150.0,
            max_blur_radius_px: 20.0,
            max_samples: 5,
        };
        // Below threshold (100 px/s < 150 px/s) -> inactive sharp pass.
        let slow = sample_velocity_blur(box_at(0.0, 0.0), box_at(2.0, 0.0), 0.02, &cfg).unwrap();
        assert!(!slow.active);

        // Fast horizontal move: 100 px over 0.016s = 6250 px/s -> clamped to 20.0 px smear.
        let fast =
            sample_velocity_blur(box_at(0.0, 10.0), box_at(100.0, 10.0), 0.016, &cfg).unwrap();
        assert!(fast.active);
        assert_eq!(fast.taps.len(), 5);
        assert!((fast.smear_x - 20.0).abs() < 1e-6);
        assert!(fast.smear_y.abs() < 1e-6);
        assert!((fast.taps[0].offset_x + 20.0).abs() < 1e-6);
        assert!(fast.taps[4].offset_x.abs() < 1e-9);
        let weight_sum: f64 = fast.taps.iter().map(|t| t.weight).sum();
        assert!((weight_sum - 1.0).abs() < 1e-9);
    }

    #[test]
    fn tracker_and_morph_sampling_track_panel_velocity_and_reject_bad_configs() {
        use doofusdock_core::{
            LayoutDocument, LayoutId, Node, Orientation, PanelDescriptor, WorkspaceId,
        };
        use std::sync::Arc;

        let cfg = MotionBlurConfig {
            enabled: true,
            ..MotionBlurConfig::default()
        };
        let mut tracker = PanelVelocityTracker::default();
        let pid = PanelId::from("p1");
        let s1 = Snapshot {
            nodes: BTreeMap::new(),
            windows: BTreeMap::new(),
            panels: BTreeMap::from([(
                pid.clone(),
                Visual {
                    bounds: box_at(0.0, 0.0),
                    clip: box_at(0.0, 0.0),
                    opacity: 1.0,
                    z: 0,
                },
            )]),
            group_rails: BTreeMap::new(),
        };
        let s2 = Snapshot {
            nodes: BTreeMap::new(),
            windows: BTreeMap::new(),
            panels: BTreeMap::from([(
                pid.clone(),
                Visual {
                    bounds: box_at(24.0, 0.0),
                    clip: box_at(24.0, 0.0),
                    opacity: 1.0,
                    z: 0,
                },
            )]),
            group_rails: BTreeMap::new(),
        };
        let r1 = tracker.sample_snapshot(&s1, 0.016, &cfg).unwrap();
        assert!(!r1[&pid].active);
        let r2 = tracker.sample_snapshot(&s2, 0.016, &cfg).unwrap();
        assert!(r2[&pid].active);

        let mut d1 = LayoutDocument::new(LayoutId::from("mb"), WorkspaceId::from("ws"));
        d1.panels = Arc::new(vec![
            PanelDescriptor::new("p1", "P1"),
            PanelDescriptor::new("p2", "P2"),
        ]);
        d1.root = Some(Node::split(
            "split",
            Orientation::Horizontal,
            vec![Node::panel("l1", "p1"), Node::panel("l2", "p2")],
            vec![0.2, 0.8],
        ));
        let mut d2 = d1.clone();
        d2.revision += 1;
        d2.root = Some(Node::split(
            "split",
            Orientation::Horizontal,
            vec![Node::panel("l1", "p1"), Node::panel("l2", "p2")],
            vec![0.8, 0.2],
        ));
        let morph = Morph::new_with_easing(
            &d1,
            &d2,
            Box2 {
                x: 0.0,
                y: 0.0,
                w: 1000.0,
                h: 400.0,
            },
            0.0,
            0.25,
            false,
            Easing::Linear,
        )
        .unwrap();
        let m = sample_morph_motion_blur(&morph, 0.125, 1.0 / 60.0, &cfg).unwrap();
        assert!(m[&pid].active);
        assert!(m[&pid].speed_px_per_sec > cfg.velocity_threshold_px_per_sec);

        let bad = MotionBlurConfig {
            max_samples: MAX_MOTION_BLUR_SAMPLES + 1,
            ..cfg
        };
        assert!(bad.validate().is_err());
    }
}
