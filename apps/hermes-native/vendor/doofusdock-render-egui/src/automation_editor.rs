//! Interactive egui view for editing normalized numeric automation lanes.
//!
//! The view reuses core lane/editor/gesture contracts. Rendering and pointer handling stay in the
//! egui adapter; history, clock validation, collision handling, and stale-state checks stay in core.

use doofusdock_core::{
    AutomationInterpolation, NumericAutomationEditor, NumericAutomationGestureSession,
    NumericAutomationLane, StreamClock, sample_cubic_bezier,
};
use egui::{Color32, Pos2, Rect, Response, Sense, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};

const MIN_EDITOR_WIDTH: f32 = 160.0;
const MIN_EDITOR_HEIGHT: f32 = 88.0;
const KEYFRAME_RADIUS: f32 = 6.0;
const PICK_RADIUS: f32 = 13.0;

/// Persistent host-side selection/gesture state for [`automation_lane_editor`].
#[derive(Clone, Default)]
pub struct AutomationLaneEditorState {
    selected_clock: Option<StreamClock>,
    gesture: Option<NumericAutomationGestureSession>,
    last_error: Option<String>,
}

impl AutomationLaneEditorState {
    pub fn selected_clock(&self) -> Option<StreamClock> {
        self.selected_clock
    }

    pub fn is_dragging(&self) -> bool {
        self.gesture.is_some()
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }
    pub fn cancel(&mut self) {
        self.gesture = None;
        self.last_error = None;
    }
}

/// Response from drawing an automation lane. `changed` is true only after a valid release commits.
pub struct AutomationLaneEditorResponse {
    pub response: Response,
    pub changed: bool,
    pub error: Option<String>,
}

/// Paint and interact with one lane using the caller-owned undoable editor.
///
/// X maps to the lane's typed-clock range and Y maps to normalized [0,1]. Click a keyframe to
/// select it, or drag it to preview a time/value change. Releasing commits one editor-history
/// entry; cancellation or invalid destinations do not alter the lane.
pub fn automation_lane_editor(
    ui: &mut Ui,
    editor: &mut NumericAutomationEditor,
    state: &mut AutomationLaneEditorState,
    desired_size: Vec2,
) -> AutomationLaneEditorResponse {
    let size = vec2(
        desired_size
            .x
            .max(MIN_EDITOR_WIDTH)
            .min(ui.available_width().max(MIN_EDITOR_WIDTH)),
        desired_size.y.max(MIN_EDITOR_HEIGHT),
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let axis = LaneClockAxis::from_lane(editor.lane());
    let start_drag = response.drag_started_by(egui::PointerButton::Primary);
    if start_drag
        && let Some(pointer) = ui
            .input(|input| input.pointer.press_origin())
            .or_else(|| response.interact_pointer_pos())
        && let Some(clock) = closest_keyframe(editor.lane(), axis, rect, pointer)
    {
        match NumericAutomationGestureSession::begin(editor, clock) {
            Ok(gesture) => {
                state.selected_clock = Some(clock);
                state.gesture = Some(gesture);
                state.last_error = None;
            }
            Err(error) => state.last_error = Some(error),
        }
    }

    if response.clicked_by(egui::PointerButton::Primary)
        && state.gesture.is_none()
        && let Some(pointer) = ui
            .input(|input| input.pointer.press_origin())
            .or_else(|| response.interact_pointer_pos())
    {
        state.selected_clock = closest_keyframe(editor.lane(), axis, rect, pointer);
        state.last_error = None;
    }

    let dragging = response.dragged_by(egui::PointerButton::Primary)
        || response.drag_stopped_by(egui::PointerButton::Primary);
    if dragging
        && let (Some(gesture), Some(pointer)) = (
            state.gesture.as_mut(),
            ui.input(|input| input.pointer.interact_pos()),
        )
    {
        let clock = axis.clock_at(rect, pointer.x);
        let value = normalized_at(rect, pointer.y);
        if let Err(error) = gesture.set_preview(clock, value) {
            state.last_error = Some(error);
        } else {
            state.last_error = None;
        }
    }

    let mut changed = false;
    if ui.input(|input| input.key_pressed(egui::Key::Escape)) {
        state.gesture = None;
        state.last_error = None;
    } else if response.drag_stopped_by(egui::PointerButton::Primary)
        && let Some(gesture) = state.gesture.take()
    {
        let destination = gesture.preview_clock();
        match gesture.commit(editor) {
            Ok(did_change) => {
                changed = did_change;
                if changed {
                    state.selected_clock = Some(destination);
                }
                state.last_error = None;
            }
            Err(error) => state.last_error = Some(error),
        }
    }

    let display_lane = state
        .gesture
        .as_ref()
        .map(NumericAutomationGestureSession::preview_lane)
        .unwrap_or_else(|| editor.lane());
    let selected = state
        .gesture
        .as_ref()
        .map(NumericAutomationGestureSession::preview_clock)
        .or(state.selected_clock);
    paint_lane(ui, rect, display_lane, axis, selected);
    if let Some(error) = state.last_error.as_deref() {
        ui.painter().text(
            rect.left_bottom() + vec2(6.0, -5.0),
            egui::Align2::LEFT_BOTTOM,
            error,
            egui::FontId::proportional(11.0),
            Color32::from_rgb(236, 106, 98),
        );
    }

    AutomationLaneEditorResponse {
        response,
        changed,
        error: state.last_error.clone(),
    }
}

fn closest_keyframe(
    lane: &NumericAutomationLane,
    axis: LaneClockAxis,
    rect: Rect,
    pointer: Pos2,
) -> Option<StreamClock> {
    lane.keyframes
        .iter()
        .filter_map(|keyframe| {
            let point = point_for_keyframe(rect, axis, keyframe);
            let distance = point.distance_sq(pointer);
            (distance <= PICK_RADIUS * PICK_RADIUS).then_some((distance, keyframe.clock))
        })
        .min_by(|left, right| left.0.total_cmp(&right.0))
        .map(|(_, clock)| clock)
}

fn point_for_keyframe(
    rect: Rect,
    axis: LaneClockAxis,
    keyframe: &doofusdock_core::NumericAutomationKeyframe,
) -> Pos2 {
    pos2(
        rect.left() + axis.fraction(keyframe.clock) * rect.width(),
        rect.bottom() - keyframe.normalized_value as f32 * rect.height(),
    )
}

fn normalized_at(rect: Rect, y: f32) -> f64 {
    (1.0 - ((y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0)) as f64
}

fn paint_lane(
    ui: &Ui,
    rect: Rect,
    lane: &NumericAutomationLane,
    axis: LaneClockAxis,
    selected: Option<StreamClock>,
) {
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, 5.0, Color32::from_rgb(27, 31, 38));
    painter.rect_stroke(
        rect,
        5.0,
        Stroke::new(1.0, Color32::from_rgb(87, 96, 108)),
        StrokeKind::Inside,
    );
    for fraction in [0.25, 0.5, 0.75] {
        let y = rect.bottom() - rect.height() * fraction;
        painter.line_segment(
            [pos2(rect.left(), y), pos2(rect.right(), y)],
            Stroke::new(1.0, Color32::from_gray(55)),
        );
    }
    for pair in lane.keyframes.windows(2) {
        let left = point_for_keyframe(rect, axis, &pair[0]);
        let right = point_for_keyframe(rect, axis, &pair[1]);
        let stroke = Stroke::new(2.0, Color32::from_rgb(115, 185, 240));
        match pair[0].interpolation_to_next {
            AutomationInterpolation::Hold => {
                let corner = pos2(right.x, left.y);
                painter.line_segment([left, corner], stroke);
                painter.line_segment([corner, right], stroke);
            }
            AutomationInterpolation::Linear => {
                painter.line_segment([left, right], stroke);
            }
            AutomationInterpolation::SmoothStep => {
                let mut previous = left;
                for sample in 1..=16 {
                    let amount = sample as f32 / 16.0;
                    let eased = doofusdock_core::sample_smoothstep(amount as f64) as f32;
                    let next = pos2(
                        egui::lerp(left.x..=right.x, amount),
                        egui::lerp(left.y..=right.y, eased),
                    );
                    painter.line_segment([previous, next], stroke);
                    previous = next;
                }
            }
            AutomationInterpolation::CubicBezier { .. } => {
                let (x1, y1, x2, y2) = pair[0]
                    .interpolation_to_next
                    .cubic_bezier_controls()
                    .expect("Bezier interpolation exposes its controls");
                let mut previous = left;
                for sample in 1..=16 {
                    let amount = sample as f64 / 16.0;
                    let eased = sample_cubic_bezier(amount, x1, y1, x2, y2) as f32;
                    let next = pos2(
                        egui::lerp(left.x..=right.x, amount as f32),
                        egui::lerp(left.y..=right.y, eased),
                    );
                    painter.line_segment([previous, next], stroke);
                    previous = next;
                }
            }
            AutomationInterpolation::CubicHermite { .. } => {
                let (tangent_start, tangent_end) = pair[0]
                    .interpolation_to_next
                    .cubic_hermite_tangents()
                    .expect("Hermite interpolation exposes its tangents");
                let mut previous = left;
                for sample in 1..=16 {
                    let amount = sample as f64 / 16.0;
                    let value = doofusdock_core::sample_cubic_hermite(
                        pair[0].normalized_value,
                        pair[1].normalized_value,
                        tangent_start,
                        tangent_end,
                        amount,
                    ) as f32;
                    let next = pos2(
                        egui::lerp(left.x..=right.x, amount as f32),
                        rect.bottom() - value * rect.height(),
                    );
                    painter.line_segment([previous, next], stroke);
                    previous = next;
                }
            }
        }
    }
    for keyframe in &lane.keyframes {
        let point = point_for_keyframe(rect, axis, keyframe);
        let is_selected = Some(keyframe.clock) == selected;
        if is_selected {
            painter.circle_stroke(
                point,
                KEYFRAME_RADIUS + 3.0,
                Stroke::new(2.0, Color32::WHITE),
            );
        }
        painter.circle_filled(
            point,
            KEYFRAME_RADIUS,
            if is_selected {
                Color32::from_rgb(255, 190, 92)
            } else {
                Color32::from_rgb(115, 185, 240)
            },
        );
    }
}

#[derive(Clone, Copy)]
enum LaneClockAxis {
    Samples { min: u64, max: u64, rate: f64 },
    Frames { min: u64, max: u64, rate: f64 },
    Beats { min: f64, max: f64, bpm: f64 },
    SimulationTicks { min: u64, max: u64, rate: f64 },
}

impl LaneClockAxis {
    fn from_lane(lane: &NumericAutomationLane) -> Self {
        let first = lane
            .keyframes
            .first()
            .expect("validated non-empty lane")
            .clock;
        let last = lane
            .keyframes
            .last()
            .expect("validated non-empty lane")
            .clock;
        match (first, last) {
            (
                StreamClock::Samples {
                    index: min,
                    rate_hz: rate,
                },
                StreamClock::Samples { index: max, .. },
            ) => {
                let (min, max) = expand_integer_range(min, max);
                Self::Samples { min, max, rate }
            }
            (
                StreamClock::Frames {
                    index: min,
                    rate_hz: rate,
                },
                StreamClock::Frames { index: max, .. },
            ) => {
                let (min, max) = expand_integer_range(min, max);
                Self::Frames { min, max, rate }
            }
            (
                StreamClock::Beats {
                    beat: min,
                    beats_per_minute: bpm,
                },
                StreamClock::Beats { beat: max, .. },
            ) => {
                let (min, max) = expand_float_range(min, max);
                Self::Beats { min, max, bpm }
            }
            (
                StreamClock::SimulationTicks {
                    index: min,
                    rate_hz: rate,
                },
                StreamClock::SimulationTicks { index: max, .. },
            ) => {
                let (min, max) = expand_integer_range(min, max);
                Self::SimulationTicks { min, max, rate }
            }
            _ => Self::Frames {
                min: 0,
                max: 1,
                rate: 1.0,
            },
        }
    }

    fn fraction(self, clock: StreamClock) -> f32 {
        let (position, min, max) = match (self, clock) {
            (Self::Samples { min, max, .. }, StreamClock::Samples { index, .. })
            | (Self::Frames { min, max, .. }, StreamClock::Frames { index, .. })
            | (
                Self::SimulationTicks { min, max, .. },
                StreamClock::SimulationTicks { index, .. },
            ) => ((index.saturating_sub(min)) as f64, 0.0, (max - min) as f64),
            (Self::Beats { min, max, .. }, StreamClock::Beats { beat, .. }) => {
                (beat - min, 0.0, max - min)
            }
            _ => return 0.0,
        };
        ((position - min) / (max - min).max(f64::EPSILON)).clamp(0.0, 1.0) as f32
    }

    fn clock_at(self, rect: Rect, x: f32) -> StreamClock {
        let t = ((x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0) as f64;
        match self {
            Self::Samples { min, max, rate } => StreamClock::Samples {
                index: index_at(min, max, t),
                rate_hz: rate,
            },
            Self::Frames { min, max, rate } => StreamClock::Frames {
                index: index_at(min, max, t),
                rate_hz: rate,
            },
            Self::SimulationTicks { min, max, rate } => StreamClock::SimulationTicks {
                index: index_at(min, max, t),
                rate_hz: rate,
            },
            Self::Beats { min, max, bpm } => StreamClock::Beats {
                beat: min + (max - min) * t,
                beats_per_minute: bpm,
            },
        }
    }
}

fn index_at(min: u64, max: u64, t: f64) -> u64 {
    min.saturating_add(((max - min) as f64 * t).round() as u64)
        .min(max)
}

fn expand_integer_range(min: u64, max: u64) -> (u64, u64) {
    if min < max {
        return (min, max);
    }
    (min.saturating_sub(60), max.saturating_add(60))
}

fn expand_float_range(min: f64, max: f64) -> (f64, f64) {
    if min < max {
        return (min, max);
    }
    (min - 1.0_f64.min(min), max + 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use doofusdock_core::{AutomationInterpolation, NumericAutomationKeyframe};

    #[test]
    fn lane_widget_paints_background_grid_curve_and_keyframes_headlessly() {
        let ctx = egui::Context::default();
        let lane = NumericAutomationLane::new(
            "x",
            vec![
                NumericAutomationKeyframe {
                    clock: StreamClock::Frames {
                        index: 0,
                        rate_hz: 60.0,
                    },
                    normalized_value: 0.2,
                    interpolation_to_next: AutomationInterpolation::SmoothStep,
                },
                NumericAutomationKeyframe {
                    clock: StreamClock::Frames {
                        index: 60,
                        rate_hz: 60.0,
                    },
                    normalized_value: 0.8,
                    interpolation_to_next: AutomationInterpolation::cubic_hermite(0.0, 0.0)
                        .unwrap(),
                },
                NumericAutomationKeyframe {
                    clock: StreamClock::Frames {
                        index: 120,
                        rate_hz: 60.0,
                    },
                    normalized_value: 0.4,
                    interpolation_to_next: AutomationInterpolation::cubic_bezier(
                        0.25, 0.1, 0.25, 1.0,
                    )
                    .unwrap(),
                },
                NumericAutomationKeyframe {
                    clock: StreamClock::Frames {
                        index: 180,
                        rate_hz: 60.0,
                    },
                    normalized_value: 0.6,
                    interpolation_to_next: AutomationInterpolation::Hold,
                },
            ],
        )
        .unwrap();
        let mut editor = NumericAutomationEditor::new(lane, 4).unwrap();
        let mut state = AutomationLaneEditorState::default();
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 180.0))),
                ..Default::default()
            },
            &mut |ui: &mut egui::Ui| {
                let _ = automation_lane_editor(ui, &mut editor, &mut state, vec2(360.0, 140.0));
            },
        );
        assert!(
            output.shapes.len() >= 8,
            "expected painted grid, curve, and keyframe shapes; got {}",
            output.shapes.len()
        );
        output.textures_delta.clear();
    }
    #[test]
    fn integer_axis_preserves_small_offsets_above_f64_integer_precision() {
        let start = 1_u64 << 53;
        let lane = NumericAutomationLane::new(
            "x",
            vec![
                NumericAutomationKeyframe {
                    clock: StreamClock::Frames {
                        index: start,
                        rate_hz: 60.0,
                    },
                    normalized_value: 0.0,
                    interpolation_to_next: AutomationInterpolation::Linear,
                },
                NumericAutomationKeyframe {
                    clock: StreamClock::Frames {
                        index: start + 1,
                        rate_hz: 60.0,
                    },
                    normalized_value: 1.0,
                    interpolation_to_next: AutomationInterpolation::Hold,
                },
            ],
        )
        .unwrap();
        let axis = LaneClockAxis::from_lane(&lane);
        assert_eq!(
            axis.fraction(StreamClock::Frames {
                index: start,
                rate_hz: 60.0
            }),
            0.0
        );
        assert_eq!(
            axis.fraction(StreamClock::Frames {
                index: start + 1,
                rate_hz: 60.0
            }),
            1.0
        );
        assert_eq!(
            axis.clock_at(Rect::from_min_size(Pos2::ZERO, vec2(100.0, 50.0)), 100.0),
            StreamClock::Frames {
                index: start + 1,
                rate_hz: 60.0
            }
        );
    }

    #[test]
    fn lane_widget_drag_commits_to_the_selected_keyframe() {
        let ctx = egui::Context::default();
        let lane = NumericAutomationLane::new(
            "x",
            vec![
                NumericAutomationKeyframe {
                    clock: StreamClock::Frames {
                        index: 0,
                        rate_hz: 60.0,
                    },
                    normalized_value: 0.0,
                    interpolation_to_next: AutomationInterpolation::Linear,
                },
                NumericAutomationKeyframe {
                    clock: StreamClock::Frames {
                        index: 60,
                        rate_hz: 60.0,
                    },
                    normalized_value: 0.5,
                    interpolation_to_next: AutomationInterpolation::Linear,
                },
                NumericAutomationKeyframe {
                    clock: StreamClock::Frames {
                        index: 120,
                        rate_hz: 60.0,
                    },
                    normalized_value: 1.0,
                    interpolation_to_next: AutomationInterpolation::Hold,
                },
            ],
        )
        .unwrap();
        let mut editor = NumericAutomationEditor::new(lane, 8).unwrap();
        let mut state = AutomationLaneEditorState::default();
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(420.0, 220.0));
        let mut lane_rect = Rect::NOTHING;
        let run = |events: Vec<egui::Event>,
                   editor: &mut NumericAutomationEditor,
                   state: &mut AutomationLaneEditorState,
                   lane_rect: &mut Rect| {
            let mut changed = false;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    focused: true,
                    events,
                    ..Default::default()
                },
                &mut |ui: &mut egui::Ui| {
                    let result = automation_lane_editor(ui, editor, state, vec2(360.0, 150.0));
                    *lane_rect = result.response.rect;
                    changed = result.changed;
                },
            );
            output.textures_delta.clear();
            changed
        };
        assert!(!run(vec![], &mut editor, &mut state, &mut lane_rect));
        let source = pos2(
            lane_rect.left() + lane_rect.width() * 0.5,
            lane_rect.bottom() - lane_rect.height() * 0.5,
        );
        let target = pos2(
            lane_rect.left() + lane_rect.width() * 0.75,
            lane_rect.bottom() - lane_rect.height() * 0.75,
        );
        run(
            vec![
                egui::Event::PointerMoved(source),
                egui::Event::PointerButton {
                    pos: source,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            &mut editor,
            &mut state,
            &mut lane_rect,
        );
        run(
            vec![egui::Event::PointerMoved(target)],
            &mut editor,
            &mut state,
            &mut lane_rect,
        );
        assert!(state.is_dragging());
        assert!(editor.lane().keyframes.iter().any(|keyframe| keyframe.clock
            == StreamClock::Frames {
                index: 60,
                rate_hz: 60.0
            }));
        let changed = run(
            vec![
                egui::Event::PointerMoved(target),
                egui::Event::PointerButton {
                    pos: target,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::default(),
                },
            ],
            &mut editor,
            &mut state,
            &mut lane_rect,
        );
        assert!(changed);
        assert!(!state.is_dragging());
        assert!(editor.lane().keyframes.iter().any(|keyframe| keyframe.clock
            == StreamClock::Frames {
                index: 90,
                rate_hz: 60.0
            }
            && (keyframe.normalized_value - 0.75).abs() < 1e-6));
        assert_eq!(editor.undo_depth(), 1);
    }
    #[test]
    fn single_beat_keyframe_gets_a_valid_interaction_range() {
        let lane = NumericAutomationLane::new(
            "x",
            vec![NumericAutomationKeyframe {
                clock: StreamClock::Beats {
                    beat: 0.0,
                    beats_per_minute: 120.0,
                },
                normalized_value: 0.5,
                interpolation_to_next: AutomationInterpolation::Linear,
            }],
        )
        .unwrap();
        let axis = LaneClockAxis::from_lane(&lane);
        assert_eq!(
            axis.fraction(StreamClock::Beats {
                beat: 0.0,
                beats_per_minute: 120.0
            }),
            0.0
        );
        assert_eq!(
            axis.clock_at(Rect::from_min_size(Pos2::ZERO, vec2(100.0, 50.0)), 100.0),
            StreamClock::Beats {
                beat: 1.0,
                beats_per_minute: 120.0
            }
        );
    }
}
