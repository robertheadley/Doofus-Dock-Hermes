//! Nine interactive CUIVRÉ / desktop UI controls built purely on egui +
//! deterministic hardware-friendly painting (`EFFECT_ACTION_PIPELINE_RFC.md` Phase 3).
//!
//! Covers `ui.segmented_control`, `ui.chip_filter`, `ui.slider_bar`,
//! `ui.meter_gauge`, `ui.sparkline_card`, `ui.piano_keyboard`,
//! `ui.wheel_control`, `ui.grouped_list`, and `ui.combobox`.

use egui::{
    Align2, Color32, CornerRadius, FontId, Pos2, Rect, Response, Role, Sense, Shape, Stroke,
    StrokeKind, Ui, WidgetInfo, epaint::Mesh, epaint::Vertex, pos2, vec2,
};
use std::collections::BTreeSet;
use std::ops::RangeInclusive;

const BG_OBSIDIAN: Color32 = Color32::from_rgb(20, 23, 30);
const BG_SURFACE: Color32 = Color32::from_rgb(35, 40, 52);
const BG_HOVER: Color32 = Color32::from_rgb(48, 55, 72);
const ACCENT_AMBER: Color32 = Color32::from_rgb(245, 158, 40);
const ACCENT_GLOW: Color32 = Color32::from_rgb(255, 206, 118);
const BORDER_STEEL: Color32 = Color32::from_rgb(66, 75, 94);
const TEXT_LIGHT: Color32 = Color32::from_rgb(236, 239, 244);
const TEXT_MUTED: Color32 = Color32::from_rgb(154, 164, 182);
const TEXT_ON_AMBER: Color32 = Color32::from_rgb(17, 19, 24);

/// Expose a selectable item (segment, chip, option) to AccessKit with its
/// visible text as the accessible name and its checked/selected state.
/// This is the same `WidgetInfo::selected` pattern `themed_checkbox` /
/// `themed_radio` use; it paints nothing and changes no hit area.
fn accessible_selected_item(
    response: &Response,
    role: Role,
    enabled: bool,
    selected: bool,
    label: &str,
) {
    response.widget_info(|| WidgetInfo::selected(role, enabled, selected, label));
}

/// Expose the wheel as an AccessKit slider: visible label as the name,
/// current value, and the fixed `-1.0..=1.0` vertical range the render
/// clamps to. Same `WidgetInfo::slider` pattern as `themed_slider`, plus
/// the range/orientation `WidgetInfo` cannot carry.
fn accessible_wheel_slider(ui: &Ui, response: &Response, enabled: bool, value: f32, label: &str) {
    response.widget_info(|| WidgetInfo::slider(enabled, f64::from(value), label));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_min_numeric_value(-1.0);
        node.set_max_numeric_value(1.0);
        node.set_orientation(accesskit::Orientation::Vertical);
    });
}

/// Expose a combobox option as an AccessKit list-box option. egui maps
/// `WidgetInfo.selected` to the toggled (checked) state, which is wrong
/// for a list-box option, so the selected state is set explicitly and
/// the toggled state cleared.
fn accessible_listbox_option(
    ui: &Ui,
    response: &Response,
    enabled: bool,
    selected: bool,
    label: &str,
) {
    accessible_selected_item(response, Role::ListBoxOption, enabled, selected, label);
    ui.ctx().accesskit_node_builder(response.id, |node| {
        node.set_selected(selected);
        node.clear_toggled();
    });
}

/// Exclusive segmented pill bar (`ui.segmented_control`). Returns `true` if `selected` changed.
pub fn segmented_control(
    ui: &mut Ui,
    id_salt: &str,
    options: &[&str],
    selected: &mut usize,
) -> bool {
    if options.is_empty() {
        return false;
    }
    *selected = (*selected).min(options.len() - 1);
    let mut changed = false;
    let enabled = ui.is_enabled();

    let item_w = (ui.available_width() / options.len() as f32).clamp(48.0, 140.0);
    let total_size = vec2(item_w * options.len() as f32, 26.0);
    let (outer_rect, _) = ui.allocate_exact_size(total_size, Sense::hover());

    ui.painter().rect_filled(outer_rect, 6.0, BG_OBSIDIAN);
    ui.painter().rect_stroke(
        outer_rect,
        6.0,
        Stroke::new(1.0, BORDER_STEEL),
        StrokeKind::Inside,
    );

    for (idx, label) in options.iter().enumerate() {
        let seg_rect = Rect::from_min_size(
            pos2(outer_rect.left() + idx as f32 * item_w, outer_rect.top()),
            vec2(item_w, total_size.y),
        )
        .shrink(2.0);
        let resp: Response = ui.interact(
            seg_rect,
            ui.make_persistent_id((id_salt, idx)),
            Sense::click(),
        );
        let is_selected = *selected == idx;
        let fill = if is_selected {
            ACCENT_AMBER
        } else if resp.hovered() {
            BG_HOVER
        } else {
            BG_SURFACE
        };
        let text_col = if is_selected {
            TEXT_ON_AMBER
        } else {
            TEXT_LIGHT
        };
        ui.painter().rect_filled(seg_rect, 4.0, fill);
        ui.painter().text(
            seg_rect.center(),
            Align2::CENTER_CENTER,
            *label,
            FontId::proportional(11.5),
            text_col,
        );
        if resp.clicked() && *selected != idx {
            *selected = idx;
            changed = true;
        }
        // Each segment is a radio button named by its visible option text;
        // the group itself has no label parameter to name it with.
        accessible_selected_item(&resp, Role::RadioButton, enabled, *selected == idx, label);
    }
    changed
}

/// Multi-select filter chip strip (`ui.chip_filter`). Returns `true` if `active` changed.
pub fn chip_filter(
    ui: &mut Ui,
    id_salt: &str,
    chips: &[&str],
    active: &mut BTreeSet<String>,
) -> bool {
    let mut changed = false;
    let enabled = ui.is_enabled();
    ui.horizontal_wrapped(|ui| {
        for (idx, chip) in chips.iter().enumerate() {
            let w = (chip.len() as f32 * 7.2 + 22.0).max(52.0);
            let (rect, resp) = ui.allocate_exact_size(vec2(w, 24.0), Sense::click());
            let _ = ui.make_persistent_id((id_salt, idx));
            let is_on = active.contains(*chip);
            let fill = if is_on {
                ACCENT_AMBER
            } else if resp.hovered() {
                BG_HOVER
            } else {
                BG_SURFACE
            };
            let stroke_col = if is_on { ACCENT_GLOW } else { BORDER_STEEL };
            ui.painter().rect_filled(rect, 12.0, fill);
            ui.painter()
                .rect_stroke(rect, 12.0, Stroke::new(1.0, stroke_col), StrokeKind::Inside);
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                *chip,
                FontId::proportional(11.0),
                if is_on { TEXT_ON_AMBER } else { TEXT_LIGHT },
            );
            if resp.clicked() {
                if is_on {
                    active.remove(*chip);
                } else {
                    active.insert((*chip).to_owned());
                }
                changed = true;
            }
            // Each chip is a toggle named by its visible text, checked
            // while it is in the active set (post-click state).
            accessible_selected_item(&resp, Role::CheckBox, enabled, active.contains(*chip), chip);
        }
    });
    changed
}

/// Horizontal metallic slider bar with numeric readout (`ui.slider_bar`).
pub fn slider_bar(
    ui: &mut Ui,
    id_salt: &str,
    label: &str,
    value: &mut f32,
    range: RangeInclusive<f32>,
    unit: &str,
) -> bool {
    let min_v = *range.start();
    let max_v = (*range.end()).max(min_v + 1e-5);
    *value = value.clamp(min_v, max_v);
    let mut changed = false;

    let width = ui.available_width().clamp(140.0, 340.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 28.0), Sense::click_and_drag());
    let _ = ui.make_persistent_id(id_salt);

    if (resp.clicked() || resp.dragged())
        && let Some(ptr) = resp.interact_pointer_pos()
    {
        let frac = ((ptr.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
        let next = min_v + frac * (max_v - min_v);
        if (next - *value).abs() > 1e-4 {
            *value = next;
            changed = true;
        }
    }

    let frac = ((*value - min_v) / (max_v - min_v)).clamp(0.0, 1.0);
    ui.painter().rect_filled(rect, 5.0, BG_OBSIDIAN);
    let fill_rect = Rect::from_min_max(
        rect.min,
        pos2(rect.left() + rect.width() * frac, rect.bottom()),
    );
    ui.painter().rect_filled(
        fill_rect,
        5.0,
        if resp.hovered() || resp.dragged() {
            ACCENT_GLOW
        } else {
            ACCENT_AMBER
        },
    );
    ui.painter().rect_stroke(
        rect,
        5.0,
        Stroke::new(1.0, BORDER_STEEL),
        StrokeKind::Inside,
    );
    ui.painter().text(
        pos2(rect.left() + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(11.0),
        if frac > 0.35 {
            TEXT_ON_AMBER
        } else {
            TEXT_LIGHT
        },
    );
    ui.painter().text(
        pos2(rect.right() - 8.0, rect.center().y),
        Align2::RIGHT_CENTER,
        format!("{:.2}{unit}", *value),
        FontId::monospace(11.0),
        if frac > 0.85 {
            TEXT_ON_AMBER
        } else {
            TEXT_LIGHT
        },
    );
    changed
}

/// Segmented peak-hold meter gauge (`ui.meter_gauge`).
pub fn meter_gauge(
    ui: &mut Ui,
    label: &str,
    normalized_level: f32,
    peak_hold: f32,
    segments: usize,
) {
    let segs = segments.clamp(4, 32);
    let level = normalized_level.clamp(0.0, 1.0);
    let peak = peak_hold.clamp(level, 1.0);

    let width = ui.available_width().clamp(140.0, 340.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, 22.0), Sense::hover());
    ui.painter().rect_filled(rect, 4.0, BG_OBSIDIAN);
    ui.painter().rect_stroke(
        rect,
        4.0,
        Stroke::new(1.0, BORDER_STEEL),
        StrokeKind::Inside,
    );

    let label_w = 64.0_f32.min(width * 0.35);
    ui.painter().text(
        pos2(rect.left() + 6.0, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(10.5),
        TEXT_MUTED,
    );

    let bar_rect = Rect::from_min_max(
        pos2(rect.left() + label_w, rect.top() + 4.0),
        pos2(rect.right() - 6.0, rect.bottom() - 4.0),
    );
    let gap = 2.0;
    let seg_w = ((bar_rect.width() - gap * (segs.saturating_sub(1) as f32)) / segs as f32).max(2.0);
    let peak_idx = ((peak * segs as f32).ceil() as usize).saturating_sub(1);

    let default_pal = WidgetStylePalette::default();
    for i in 0..segs {
        let thresh = (i + 1) as f32 / segs as f32;
        let active = level >= thresh - (0.5 / segs as f32);
        let is_peak = peak > 0.01 && i == peak_idx;
        let seg_color = if active || is_peak {
            if thresh > 0.85 {
                default_pal.danger_peak
            } else if thresh > 0.65 {
                default_pal.accent_glow
            } else {
                default_pal.accent
            }
        } else {
            default_pal.bg_surface
        };
        let x0 = bar_rect.left() + i as f32 * (seg_w + gap);
        let s_rect = Rect::from_min_size(pos2(x0, bar_rect.top()), vec2(seg_w, bar_rect.height()));
        ui.painter().rect_filled(s_rect, 1.5, seg_color);
    }
}

/// Compact KPI telemetry card with embedded normalized sparkline (`ui.sparkline_card`).
pub fn sparkline_card(ui: &mut Ui, title: &str, value_text: &str, samples: &[f32]) {
    let width = ui.available_width().clamp(140.0, 260.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, 64.0), Sense::hover());
    ui.painter().rect_filled(rect, 6.0, BG_OBSIDIAN);
    ui.painter().rect_stroke(
        rect,
        6.0,
        Stroke::new(1.0, BORDER_STEEL),
        StrokeKind::Inside,
    );

    ui.painter().text(
        pos2(rect.left() + 8.0, rect.top() + 12.0),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(11.0),
        TEXT_MUTED,
    );
    ui.painter().text(
        pos2(rect.right() - 8.0, rect.top() + 12.0),
        Align2::RIGHT_CENTER,
        value_text,
        FontId::monospace(12.0),
        ACCENT_GLOW,
    );

    if samples.len() >= 2 {
        let plot = Rect::from_min_max(
            pos2(rect.left() + 8.0, rect.top() + 26.0),
            pos2(rect.right() - 8.0, rect.bottom() - 6.0),
        );
        let min_v = samples.iter().copied().fold(f32::INFINITY, f32::min);
        let max_v = samples.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let span = (max_v - min_v).max(1e-4);
        let pts: Vec<Pos2> = samples
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let u = i as f32 / (samples.len() - 1) as f32;
                let v = ((*s - min_v) / span).clamp(0.0, 1.0);
                pos2(
                    plot.left() + u * plot.width(),
                    plot.bottom() - v * plot.height(),
                )
            })
            .collect();
        ui.painter()
            .add(Shape::line(pts, Stroke::new(1.75, ACCENT_AMBER)));
    }
}

/// Interactive octave piano keyboard (`ui.piano_keyboard`). Returns clicked MIDI note if pressed.
pub fn piano_keyboard(
    ui: &mut Ui,
    id_salt: &str,
    start_midi: u8,
    octaves: u8,
    active_notes: &mut BTreeSet<u8>,
) -> Option<u8> {
    let octs = octaves.clamp(1, 3);
    let white_count = usize::from(octs) * 7;
    let total_w = ui.available_width().clamp(160.0, 380.0);
    let white_w = total_w / white_count as f32;
    let key_h = 56.0;
    let (rect, _) = ui.allocate_exact_size(vec2(total_w, key_h), Sense::hover());

    let white_offsets = [0u8, 2, 4, 5, 7, 9, 11];
    let black_slots: [(usize, u8); 5] = [(0, 1), (1, 3), (3, 6), (4, 8), (5, 10)];
    let mut toggled = None;

    let default_pal = WidgetStylePalette::default();
    for oct in 0..usize::from(octs) {
        let base = start_midi.saturating_add((oct * 12) as u8);
        for (wi, &semi) in white_offsets.iter().enumerate() {
            let midi = base.saturating_add(semi);
            let x = rect.left() + (oct * 7 + wi) as f32 * white_w;
            let krect = Rect::from_min_size(pos2(x, rect.top()), vec2(white_w - 1.0, key_h));
            let resp = ui.interact(
                krect,
                ui.make_persistent_id((id_salt, midi)),
                Sense::click(),
            );
            let active = active_notes.contains(&midi);
            let fill = if active {
                default_pal.accent
            } else if resp.hovered() {
                mix_c(default_pal.key_white_top(), default_pal.text_primary, 0.14)
            } else {
                default_pal.key_white_top()
            };
            ui.painter().rect_filled(krect, 2.0, fill);
            ui.painter().rect_stroke(
                krect,
                2.0,
                Stroke::new(1.0, BG_OBSIDIAN),
                StrokeKind::Inside,
            );
            if resp.clicked() {
                if active {
                    active_notes.remove(&midi);
                } else {
                    active_notes.insert(midi);
                }
                toggled = Some(midi);
            }
        }
    }

    for oct in 0..usize::from(octs) {
        let base = start_midi.saturating_add((oct * 12) as u8);
        for &(after_white, semi) in &black_slots {
            let midi = base.saturating_add(semi);
            let bw = white_w * 0.62;
            let x = rect.left() + (oct * 7 + after_white) as f32 * white_w + white_w - bw * 0.5;
            let brect = Rect::from_min_size(pos2(x, rect.top()), vec2(bw, key_h * 0.62));
            let resp = ui.interact(
                brect,
                ui.make_persistent_id((id_salt, midi)),
                Sense::click(),
            );
            let active = active_notes.contains(&midi);
            let fill = if active {
                ACCENT_AMBER
            } else if resp.hovered() {
                BG_HOVER
            } else {
                BG_OBSIDIAN
            };
            ui.painter().rect_filled(brect, 2.0, fill);
            ui.painter().rect_stroke(
                brect,
                2.0,
                Stroke::new(1.0, BORDER_STEEL),
                StrokeKind::Inside,
            );
            if resp.clicked() {
                if active {
                    active_notes.remove(&midi);
                } else {
                    active_notes.insert(midi);
                }
                toggled = Some(midi);
            }
        }
    }
    toggled
}

/// Pitch-bend / modulation vertical wheel control (`ui.wheel_control`). `value` in `-1.0..=1.0`.
pub fn wheel_control(
    ui: &mut Ui,
    id_salt: &str,
    label: &str,
    value: &mut f32,
    spring_return: bool,
) -> bool {
    *value = value.clamp(-1.0, 1.0);
    let mut changed = false;
    let (rect, resp) = ui.allocate_exact_size(vec2(38.0, 74.0), Sense::click_and_drag());
    let _ = ui.make_persistent_id(id_salt);

    if resp.dragged() {
        let next = (*value - resp.drag_delta().y / (rect.height() * 0.45)).clamp(-1.0, 1.0);
        if (next - *value).abs() > 1e-4 {
            *value = next;
            changed = true;
        }
    } else if spring_return && !resp.is_pointer_button_down_on() && value.abs() > 1e-4 {
        *value = 0.0;
        changed = true;
    }
    accessible_wheel_slider(ui, &resp, ui.is_enabled(), *value, label);

    ui.painter().rect_filled(rect, 6.0, BG_OBSIDIAN);
    ui.painter().rect_stroke(
        rect,
        6.0,
        Stroke::new(1.0, BORDER_STEEL),
        StrokeKind::Inside,
    );
    let thumb_y = rect.center().y - (*value) * (rect.height() * 0.34);
    let thumb = Rect::from_center_size(pos2(rect.center().x, thumb_y), vec2(26.0, 10.0));
    ui.painter().rect_filled(thumb, 3.0, ACCENT_AMBER);
    ui.painter().text(
        pos2(rect.center().x, rect.bottom() - 8.0),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(9.5),
        TEXT_MUTED,
    );
    changed
}

/// Sectioned selectable list (`ui.grouped_list`). Returns `true` when selection changed.
pub fn grouped_list(
    ui: &mut Ui,
    id_salt: &str,
    groups: &[(&str, &[&str])],
    selected: &mut Option<String>,
) -> bool {
    let mut changed = false;
    for (g_idx, (header, items)) in groups.iter().enumerate() {
        ui.label(egui::RichText::new(*header).small().color(TEXT_MUTED));
        for (i_idx, item) in items.iter().enumerate() {
            let width = ui.available_width().clamp(120.0, 280.0);
            let (rect, resp) = ui.allocate_exact_size(vec2(width, 22.0), Sense::click());
            let _ = ui.make_persistent_id((id_salt, g_idx, i_idx));
            let is_sel = selected.as_deref() == Some(*item);
            let fill = if is_sel {
                ACCENT_AMBER
            } else if resp.hovered() {
                BG_HOVER
            } else {
                BG_SURFACE
            };
            ui.painter().rect_filled(rect, 4.0, fill);
            ui.painter().text(
                pos2(rect.left() + 8.0, rect.center().y),
                Align2::LEFT_CENTER,
                *item,
                FontId::proportional(11.5),
                if is_sel { TEXT_ON_AMBER } else { TEXT_LIGHT },
            );
            if resp.clicked() && !is_sel {
                *selected = Some((*item).to_owned());
                changed = true;
            }
        }
    }
    changed
}

/// Searchable filterable combobox (`ui.combobox`). Returns `true` when `selected` changed.
pub fn combobox(
    ui: &mut Ui,
    id_salt: &str,
    label: &str,
    options: &[&str],
    filter_text: &mut String,
    selected: &mut String,
) -> bool {
    let mut changed = false;
    let enabled = ui.is_enabled();
    ui.horizontal(|ui| {
        let label_response = ui.label(label);
        let edit_response = ui.add(
            egui::TextEdit::singleline(filter_text)
                .id_salt((id_salt, "filter"))
                .desired_width(120.0)
                .hint_text("Filter..."),
        );
        // The filter field is the editable half of the combobox: name it
        // from the visible label next to it and report the combobox role.
        // Its text value / placeholder stay exactly as egui set them.
        let edit_id = edit_response.id;
        edit_response.labelled_by(label_response.id);
        ui.ctx().accesskit_node_builder(edit_id, |node| {
            node.set_role(accesskit::Role::EditableComboBox);
            node.set_expanded(true);
        });
    });
    let needle = filter_text.trim().to_ascii_lowercase();
    let matching: Vec<&str> = options
        .iter()
        .copied()
        .filter(|o| needle.is_empty() || o.to_ascii_lowercase().contains(&needle))
        .take(6)
        .collect();
    for (idx, opt) in matching.iter().enumerate() {
        let width = ui.available_width().clamp(120.0, 240.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(width, 20.0), Sense::click());
        let _ = ui.make_persistent_id((id_salt, "opt", idx));
        let is_sel = selected == *opt;
        ui.painter().rect_filled(
            rect,
            3.0,
            if is_sel {
                ACCENT_AMBER
            } else if resp.hovered() {
                BG_HOVER
            } else {
                BG_SURFACE
            },
        );
        ui.painter().text(
            pos2(rect.left() + 6.0, rect.center().y),
            Align2::LEFT_CENTER,
            *opt,
            FontId::proportional(11.0),
            if is_sel { TEXT_ON_AMBER } else { TEXT_LIGHT },
        );
        if resp.clicked() && selected != *opt {
            *selected = (*opt).to_owned();
            changed = true;
        }
        accessible_listbox_option(ui, &resp, enabled, selected == *opt, opt);
    }
    changed
}

fn mix_c(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    Color32::from_rgba_unmultiplied(
        (f32::from(a.r()) * inv + f32::from(b.r()) * t).round() as u8,
        (f32::from(a.g()) * inv + f32::from(b.g()) * t).round() as u8,
        (f32::from(a.b()) * inv + f32::from(b.b()) * t).round() as u8,
        (f32::from(a.a()) * inv + f32::from(b.a()) * t).round() as u8,
    )
}

fn alpha_c(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

fn paint_vgrad_box(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    top: Color32,
    bottom: Color32,
) {
    if rect.width() <= 1.0 || rect.height() <= 1.0 {
        return;
    }
    let steps = 6usize;
    let r_u8 = radius.round().clamp(0.0, 16.0) as u8;
    painter.rect_filled(rect, CornerRadius::same(r_u8), mix_c(top, bottom, 0.5));
    let inner = rect.shrink(1.0);
    if inner.width() <= 1.0 || inner.height() <= 1.0 {
        return;
    }
    let strip_h = inner.height() / steps as f32;
    for i in 0..steps {
        let t = (i as f32 + 0.5) / steps as f32;
        let y0 = inner.top() + i as f32 * strip_h;
        let y1 = (y0 + strip_h + 0.4).min(inner.bottom());
        let sr = Rect::from_min_max(pos2(inner.left(), y0), pos2(inner.right(), y1));
        let cr = if i == 0 {
            CornerRadius {
                nw: r_u8.saturating_sub(1),
                ne: r_u8.saturating_sub(1),
                sw: 0,
                se: 0,
            }
        } else if i + 1 == steps {
            CornerRadius {
                nw: 0,
                ne: 0,
                sw: r_u8.saturating_sub(1),
                se: r_u8.saturating_sub(1),
            }
        } else {
            CornerRadius::ZERO
        };
        painter.rect_filled(sr, cr, mix_c(top, bottom, t));
    }
}

fn paint_soft_glow(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    color: Color32,
    peak_alpha: u8,
) {
    let r = radius.round().clamp(1.0, 14.0) as u8;
    for (expand, frac) in [(5.0_f32, 0.14_f32), (3.0, 0.28), (1.4, 0.55)] {
        let a = (f32::from(peak_alpha) * frac).round().clamp(2.0, 120.0) as u8;
        painter.rect_stroke(
            rect.expand(expand),
            CornerRadius::same(r.saturating_add(1)),
            Stroke::new(2.2, alpha_c(color, a)),
            StrokeKind::Outside,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_beveled_cap(
    painter: &egui::Painter,
    rect: Rect,
    radius: f32,
    top: Color32,
    bottom: Color32,
    border: Color32,
    rim_highlight: Color32,
    shadow_col: Color32,
) {
    let r_u8 = radius.round().clamp(0.0, 14.0) as u8;
    painter.rect_filled(
        rect.translate(vec2(0.0, 1.2)),
        CornerRadius::same(r_u8),
        alpha_c(shadow_col, 130),
    );
    paint_vgrad_box(painter, rect, radius, top, bottom);
    painter.rect_stroke(
        rect,
        CornerRadius::same(r_u8),
        Stroke::new(0.85, border),
        StrokeKind::Inside,
    );
    if rect.width() > 6.0 && rect.height() > 5.0 {
        painter.line_segment(
            [
                pos2(rect.left() + 2.0, rect.top() + 1.0),
                pos2(rect.right() - 2.0, rect.top() + 1.0),
            ],
            Stroke::new(0.85, alpha_c(rim_highlight, 135)),
        );
    }
}

/// Token-driven color, surface, sheen, and typography scale palette passed by the theme host.
#[derive(Clone, Copy, Debug)]
pub struct WidgetStylePalette {
    pub bg_base: Color32,
    pub bg_surface: Color32,
    pub bg_well: Color32,
    pub bg_hover: Color32,
    pub border_dark: Color32,
    pub border_light: Color32,
    pub accent: Color32,
    pub accent_glow: Color32,
    pub secondary_accent: Color32,
    pub danger_peak: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub text_on_accent: Color32,
    pub highlight_opacity: f32,
    pub metallic_sheen: f32,
    pub font_scale: f32,
}

impl Default for WidgetStylePalette {
    fn default() -> Self {
        Self {
            bg_base: Color32::from_rgb(11, 13, 18),
            bg_surface: Color32::from_rgb(20, 23, 30),
            bg_well: Color32::from_rgb(8, 10, 14),
            bg_hover: Color32::from_rgb(31, 36, 46),
            border_dark: Color32::from_rgb(7, 9, 12),
            border_light: Color32::from_rgb(48, 56, 70),
            accent: ACCENT_AMBER,
            accent_glow: ACCENT_GLOW,
            secondary_accent: Color32::from_rgb(82, 224, 240),
            danger_peak: Color32::from_rgb(235, 78, 58),
            text_primary: TEXT_LIGHT,
            text_muted: TEXT_MUTED,
            text_on_accent: TEXT_ON_AMBER,
            highlight_opacity: 0.28,
            metallic_sheen: 0.30,
            font_scale: 0.94,
        }
    }
}

impl WidgetStylePalette {
    fn fs(self, px: f32) -> f32 {
        (px * self.font_scale.clamp(0.75, 1.5)).max(6.5)
    }

    fn card_top(self) -> Color32 {
        mix_c(
            self.bg_surface,
            self.border_light,
            0.14 + 0.12 * self.metallic_sheen,
        )
    }

    fn card_bottom(self) -> Color32 {
        mix_c(self.bg_well, self.bg_base, 0.55)
    }

    fn card_hover_top(self) -> Color32 {
        mix_c(self.card_top(), self.bg_hover, 0.55)
    }

    fn border_subtle(self) -> Color32 {
        mix_c(self.bg_surface, self.border_light, 0.58)
    }

    fn border_active(self) -> Color32 {
        mix_c(self.accent, self.accent_glow, 0.42)
    }

    fn active_top(self) -> Color32 {
        mix_c(self.accent, self.accent_glow, 0.48)
    }

    fn active_bottom(self) -> Color32 {
        mix_c(self.accent, self.bg_well, 0.32)
    }

    fn brass_tint_top(self) -> Color32 {
        mix_c(self.bg_surface, self.accent, 0.24)
    }

    fn brass_tint_bottom(self) -> Color32 {
        mix_c(self.bg_well, self.accent, 0.10)
    }

    fn key_white_top(self) -> Color32 {
        // Preserve the theme's subtle chromatic tint from `text_primary` while
        // keeping natural piano keys unmistakably crisp white ivory/acrylic.
        mix_c(self.text_primary, Color32::WHITE, 0.78)
    }

    fn key_white_bottom(self) -> Color32 {
        mix_c(
            mix_c(self.text_primary, self.text_muted, 0.12),
            Color32::WHITE,
            0.58,
        )
    }

    fn key_black_top(self) -> Color32 {
        mix_c(self.border_dark, self.bg_well, 0.35)
    }

    fn key_black_bottom(self) -> Color32 {
        self.border_dark
    }
}

/// Rect-bounded styled segmented control (`"nav-tabs"`, `"metallic-grid"`, `"mini-toggle"`, or `"pill"`).
#[allow(clippy::too_many_arguments)]
pub fn segmented_control_in_rect(
    ui: &mut Ui,
    rect: Rect,
    id_salt: &str,
    label: Option<&str>,
    options: &[&str],
    selected: &mut usize,
    style_variant: Option<&str>,
    palette: &WidgetStylePalette,
) -> bool {
    if options.is_empty() || rect.width() < 8.0 || rect.height() < 8.0 {
        return false;
    }
    *selected = (*selected).min(options.len() - 1);
    let mut changed = false;
    let enabled = ui.is_enabled();
    let variant = style_variant.unwrap_or("pill");

    match variant {
        "nav-tabs" => {
            let weights: Vec<f32> = options
                .iter()
                .map(|o| (o.len() as f32 * 5.6 + 16.0).max(36.0))
                .collect();
            let total_w: f32 = weights.iter().sum::<f32>().max(1.0);
            let scale = (rect.width() / total_w).min(1.10);
            let actual_total = total_w * scale;
            let mut x = rect.left() + ((rect.width() - actual_total) * 0.5).max(0.0);
            for (idx, opt) in options.iter().enumerate() {
                let slot_w = weights[idx] * scale;
                let seg_r = Rect::from_min_size(pos2(x, rect.top()), vec2(slot_w, rect.height()));
                x += slot_w;
                let resp = ui.interact(
                    seg_r,
                    ui.make_persistent_id((id_salt, "nav", idx)),
                    Sense::click(),
                );
                let is_sel = *selected == idx;
                accessible_selected_item(&resp, Role::RadioButton, enabled, is_sel, opt);
                let txt_col = if is_sel {
                    mix_c(palette.accent_glow, palette.text_primary, 0.20)
                } else if resp.hovered() {
                    palette.text_primary
                } else {
                    palette.text_muted
                };
                ui.painter().text(
                    seg_r.center(),
                    Align2::CENTER_CENTER,
                    *opt,
                    FontId::proportional(palette.fs(9.6)),
                    txt_col,
                );
                if is_sel {
                    let ul_w = (seg_r.width() * 0.78).min(104.0);
                    let x0 = seg_r.center().x - ul_w * 0.5;
                    let x1 = seg_r.center().x + ul_w * 0.5;
                    let y = rect.bottom() - 2.0;
                    ui.painter().line_segment(
                        [pos2(x0, y), pos2(x1, y)],
                        Stroke::new(4.0, alpha_c(palette.accent, 52)),
                    );
                    ui.painter().line_segment(
                        [pos2(x0, y), pos2(x1, y)],
                        Stroke::new(1.6, palette.accent_glow),
                    );
                }
                if resp.clicked() && *selected != idx {
                    *selected = idx;
                    changed = true;
                }
            }
        }
        "metallic-grid" => {
            let gap = 4.0_f32;
            let n = options.len();
            let cell_w = ((rect.width() - gap * (n.saturating_sub(1)) as f32) / n as f32).max(12.0);
            for (idx, opt) in options.iter().enumerate() {
                let x = rect.left() + idx as f32 * (cell_w + gap);
                let cell_r = Rect::from_min_size(pos2(x, rect.top()), vec2(cell_w, rect.height()));
                let resp = ui.interact(
                    cell_r,
                    ui.make_persistent_id((id_salt, "mgrid", idx)),
                    Sense::click(),
                );
                let is_sel = *selected == idx;
                accessible_selected_item(&resp, Role::RadioButton, enabled, is_sel, opt);
                if is_sel {
                    paint_soft_glow(ui.painter(), cell_r, 4.0, palette.accent, 92);
                    paint_beveled_cap(
                        ui.painter(),
                        cell_r,
                        3.5,
                        palette.active_top(),
                        palette.active_bottom(),
                        mix_c(palette.accent_glow, palette.text_primary, 0.25),
                        palette.text_primary,
                        palette.border_dark,
                    );
                } else {
                    paint_beveled_cap(
                        ui.painter(),
                        cell_r,
                        3.5,
                        if resp.hovered() {
                            palette.card_hover_top()
                        } else {
                            palette.card_top()
                        },
                        palette.card_bottom(),
                        palette.border_subtle(),
                        palette.border_light,
                        palette.border_dark,
                    );
                }
                ui.painter().text(
                    cell_r.center(),
                    Align2::CENTER_CENTER,
                    *opt,
                    FontId::proportional(palette.fs(10.0)),
                    if is_sel {
                        palette.text_on_accent
                    } else {
                        palette.text_primary
                    },
                );
                if resp.clicked() && *selected != idx {
                    *selected = idx;
                    changed = true;
                }
            }
        }
        "mini-toggle" | "mini-toggle-compact" => {
            let label_w = if let Some(lbl) = label
                && !lbl.is_empty()
            {
                let lw = (rect.width() * 0.25).clamp(28.0, 38.0);
                ui.painter().text(
                    pos2(rect.left(), rect.center().y),
                    Align2::LEFT_CENTER,
                    lbl,
                    FontId::proportional(palette.fs(8.6)),
                    palette.text_muted,
                );
                lw
            } else {
                0.0
            };
            let group_r = Rect::from_min_max(
                pos2(rect.left() + label_w, rect.top() + 0.5),
                pos2(rect.right(), rect.bottom() - 0.5),
            );
            ui.painter().rect_filled(group_r, 3.0, palette.bg_well);
            ui.painter().rect_stroke(
                group_r,
                3.0,
                Stroke::new(0.85, palette.border_subtle()),
                StrokeKind::Inside,
            );
            let n = options.len() as f32;
            let cell_w = group_r.width() / n;
            let sel_top = mix_c(palette.bg_surface, palette.secondary_accent, 0.22);
            let sel_bot = mix_c(palette.bg_base, palette.secondary_accent, 0.12);
            let sel_stroke = mix_c(palette.border_light, palette.secondary_accent, 0.36);
            for (idx, opt) in options.iter().enumerate() {
                let cr = Rect::from_min_size(
                    pos2(group_r.left() + idx as f32 * cell_w, group_r.top()),
                    vec2(cell_w, group_r.height()),
                )
                .shrink(1.0);
                let resp = ui.interact(
                    cr,
                    ui.make_persistent_id((id_salt, "mini", idx)),
                    Sense::click(),
                );
                let is_sel = *selected == idx;
                accessible_selected_item(&resp, Role::RadioButton, enabled, is_sel, opt);
                if is_sel {
                    paint_vgrad_box(ui.painter(), cr, 2.5, sel_top, sel_bot);
                    ui.painter().rect_stroke(
                        cr,
                        2.5,
                        Stroke::new(0.85, sel_stroke),
                        StrokeKind::Inside,
                    );
                } else if resp.hovered() {
                    ui.painter().rect_filled(cr, 2.5, palette.bg_hover);
                }
                ui.painter().text(
                    cr.center(),
                    Align2::CENTER_CENTER,
                    *opt,
                    FontId::proportional(palette.fs(7.9)),
                    if is_sel {
                        palette.text_primary
                    } else {
                        palette.text_muted
                    },
                );
                if resp.clicked() && *selected != idx {
                    *selected = idx;
                    changed = true;
                }
            }
        }
        _ => {
            ui.painter().rect_filled(rect, 3.5, palette.bg_well);
            ui.painter().rect_stroke(
                rect,
                3.5,
                Stroke::new(0.85, palette.border_subtle()),
                StrokeKind::Inside,
            );
            let n = options.len() as f32;
            let cell_w = rect.width() / n;
            for (idx, opt) in options.iter().enumerate() {
                let cr = Rect::from_min_size(
                    pos2(rect.left() + idx as f32 * cell_w, rect.top()),
                    vec2(cell_w, rect.height()),
                )
                .shrink(1.8);
                let resp = ui.interact(
                    cr,
                    ui.make_persistent_id((id_salt, "pill", idx)),
                    Sense::click(),
                );
                let is_sel = *selected == idx;
                accessible_selected_item(&resp, Role::RadioButton, enabled, is_sel, opt);
                if is_sel {
                    paint_vgrad_box(
                        ui.painter(),
                        cr,
                        3.0,
                        mix_c(palette.card_top(), palette.border_light, 0.25),
                        palette.card_bottom(),
                    );
                    ui.painter().rect_stroke(
                        cr,
                        3.0,
                        Stroke::new(0.85, mix_c(palette.border_light, palette.text_muted, 0.25)),
                        StrokeKind::Inside,
                    );
                } else if resp.hovered() {
                    ui.painter().rect_filled(cr, 3.0, palette.bg_hover);
                }
                ui.painter().text(
                    cr.center(),
                    Align2::CENTER_CENTER,
                    *opt,
                    FontId::proportional(palette.fs(9.1)),
                    if is_sel {
                        palette.text_primary
                    } else {
                        palette.text_muted
                    },
                );
                if resp.clicked() && *selected != idx {
                    *selected = idx;
                    changed = true;
                }
            }
        }
    }
    changed
}

/// Rect-bounded chip filter strip (`ui.chip_filter`). Returns `true` if `active` changed.
pub fn chip_filter_in_rect(
    ui: &mut Ui,
    rect: Rect,
    id_salt: &str,
    chips: &[&str],
    active: &mut BTreeSet<String>,
    multi_select: bool,
    palette: &WidgetStylePalette,
) -> bool {
    if chips.is_empty() || rect.width() < 8.0 {
        return false;
    }
    let mut changed = false;
    let enabled = ui.is_enabled();
    let mut cx = rect.left();
    let cy = rect.center().y;
    let h = rect.height().clamp(16.0, 22.0);
    for (idx, chip) in chips.iter().enumerate() {
        let w = (chip.len() as f32 * 5.5 + 16.0).clamp(30.0, 152.0);
        if cx + w > rect.right() + 2.0 {
            break;
        }
        let cr = Rect::from_center_size(pos2(cx + w * 0.5, cy), vec2(w, h));
        let resp = ui.interact(
            cr,
            ui.make_persistent_id((id_salt, "chip", idx)),
            Sense::click(),
        );
        let is_on = active.contains(*chip);
        // Multi-select chips toggle independently (checkbox); single-select
        // chips are exclusive (radio button).
        accessible_selected_item(
            &resp,
            if multi_select {
                Role::CheckBox
            } else {
                Role::RadioButton
            },
            enabled,
            is_on,
            chip,
        );
        if is_on {
            paint_vgrad_box(
                ui.painter(),
                cr,
                3.5,
                palette.brass_tint_top(),
                palette.brass_tint_bottom(),
            );
            ui.painter().rect_stroke(
                cr,
                3.5,
                Stroke::new(0.9, palette.border_active()),
                StrokeKind::Inside,
            );
        } else {
            paint_vgrad_box(
                ui.painter(),
                cr,
                3.5,
                if resp.hovered() {
                    palette.card_hover_top()
                } else {
                    palette.card_top()
                },
                palette.card_bottom(),
            );
            ui.painter().rect_stroke(
                cr,
                3.5,
                Stroke::new(0.85, palette.border_subtle()),
                StrokeKind::Inside,
            );
        }
        ui.painter().text(
            cr.center(),
            Align2::CENTER_CENTER,
            *chip,
            FontId::proportional(palette.fs(9.0)),
            if is_on {
                palette.accent_glow
            } else {
                mix_c(palette.text_muted, palette.text_primary, 0.45)
            },
        );
        if resp.clicked() {
            if is_on {
                active.remove(*chip);
            } else {
                if !multi_select {
                    active.clear();
                }
                active.insert((*chip).to_owned());
            }
            changed = true;
        }
        cx += w + 5.0;
    }
    changed
}

/// Rect-bounded slider bar (`"inline-track"`, `"micro"`, `"dual-tone-groove"`, or default).
#[allow(clippy::too_many_arguments)]
pub fn slider_bar_in_rect(
    ui: &mut Ui,
    rect: Rect,
    id_salt: &str,
    label: &str,
    value: &mut f32,
    range: RangeInclusive<f32>,
    unit: &str,
    style_variant: Option<&str>,
    palette: &WidgetStylePalette,
) -> bool {
    let min_v = *range.start();
    let max_v = (*range.end()).max(min_v + 1e-5);
    *value = value.clamp(min_v, max_v);
    let mut changed = false;
    let variant = style_variant.unwrap_or("inline-track");
    let resp = ui.interact(
        rect,
        ui.make_persistent_id((id_salt, "sbar")),
        Sense::click_and_drag(),
    );
    if (resp.clicked() || resp.dragged())
        && let Some(ptr) = resp.interact_pointer_pos()
    {
        let frac = ((ptr.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
        let next = min_v + frac * (max_v - min_v);
        if (next - *value).abs() > 1e-4 {
            *value = next;
            changed = true;
        }
    }
    let frac = ((*value - min_v) / (max_v - min_v)).clamp(0.0, 1.0);

    match variant {
        "dual-tone-groove" => {
            ui.painter().rect_filled(rect, 3.5, palette.bg_well);
            ui.painter().rect_stroke(
                rect,
                3.5,
                Stroke::new(0.85, palette.border_subtle()),
                StrokeKind::Inside,
            );
            ui.painter().line_segment(
                [
                    pos2(rect.left() + 3.0, rect.top() + 1.0),
                    pos2(rect.right() - 3.0, rect.top() + 1.0),
                ],
                Stroke::new(1.2, alpha_c(palette.border_dark, 180)),
            );
            for i in 1..8 {
                let x = rect.left() + rect.width() * (i as f32 / 8.0);
                ui.painter().line_segment(
                    [pos2(x, rect.top() + 3.0), pos2(x, rect.bottom() - 3.0)],
                    Stroke::new(0.9, alpha_c(palette.border_light, 55)),
                );
            }
            let mid_x = rect.left() + rect.width() * 0.48;
            let bar_y = rect.center().y;
            let amber_r = Rect::from_min_max(
                pos2(rect.left() + 6.0, bar_y - 3.0),
                pos2(mid_x - 4.0, bar_y + 3.0),
            );
            let cyan_r = Rect::from_min_max(
                pos2(mid_x + 4.0, bar_y - 3.0),
                pos2(rect.right() - 6.0, bar_y + 3.0),
            );
            paint_soft_glow(ui.painter(), amber_r, 2.5, palette.accent, 78);
            paint_vgrad_box(
                ui.painter(),
                amber_r,
                2.0,
                mix_c(palette.accent, palette.accent_glow, 0.40),
                palette.accent,
            );
            paint_soft_glow(ui.painter(), cyan_r, 2.5, palette.secondary_accent, 70);
            paint_vgrad_box(
                ui.painter(),
                cyan_r,
                2.0,
                mix_c(palette.secondary_accent, palette.text_primary, 0.25),
                palette.secondary_accent,
            );

            let thumb_x1 = rect.left() + rect.width() * (0.28 + 0.14 * frac);
            let thumb_x2 = rect.left() + rect.width() * (0.64 + 0.12 * frac);
            for tx in [thumb_x1, thumb_x2] {
                let tr = Rect::from_center_size(pos2(tx, bar_y), vec2(11.0, 14.0));
                paint_beveled_cap(
                    ui.painter(),
                    tr,
                    2.5,
                    mix_c(palette.text_primary, palette.border_light, 0.20),
                    mix_c(palette.bg_surface, palette.text_muted, 0.35),
                    palette.border_light,
                    palette.text_primary,
                    palette.border_dark,
                );
                ui.painter().line_segment(
                    [
                        pos2(tr.center().x, tr.top() + 2.5),
                        pos2(tr.center().x, tr.bottom() - 2.5),
                    ],
                    Stroke::new(0.8, alpha_c(palette.border_dark, 180)),
                );
            }
        }
        "micro" | "inline-track" => {
            let is_micro = variant == "micro";
            let lbl_sz = palette.fs(if is_micro { 8.3 } else { 9.2 });
            let val_text = if (*value - value.round()).abs() < 0.05 {
                format!(
                    "{:.0}{}{unit}",
                    value.round(),
                    if unit.is_empty() || unit == "%" {
                        ""
                    } else {
                        " "
                    }
                )
            } else {
                format!("{:.1}{unit}", *value)
            };
            ui.painter().text(
                pos2(rect.left() + 1.0, rect.top() + 6.0),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(lbl_sz),
                palette.text_muted,
            );
            ui.painter().text(
                pos2(rect.right() - 1.0, rect.top() + 6.0),
                Align2::RIGHT_CENTER,
                val_text,
                FontId::proportional(lbl_sz),
                palette.text_primary,
            );
            let track_y =
                (rect.top() + if is_micro { 16.0 } else { 19.0 }).min(rect.bottom() - 5.0);
            let track_r = Rect::from_min_max(
                pos2(rect.left() + 1.0, track_y - 1.8),
                pos2(rect.right() - 1.0, track_y + 1.8),
            );
            ui.painter().rect_filled(track_r, 1.8, palette.bg_well);
            ui.painter().rect_stroke(
                track_r,
                1.8,
                Stroke::new(0.75, palette.border_subtle()),
                StrokeKind::Inside,
            );
            let fill_x = track_r.left() + track_r.width() * frac;
            if fill_x > track_r.left() + 1.0 {
                let fill_r = Rect::from_min_max(track_r.min, pos2(fill_x, track_r.bottom()));
                ui.painter()
                    .rect_filled(fill_r.expand(1.0), 2.0, alpha_c(palette.accent, 45));
                ui.painter().rect_filled(fill_r, 1.8, palette.accent);
            }
            let thumb_sz = if is_micro {
                vec2(8.0, 11.0)
            } else {
                vec2(10.0, 13.0)
            };
            let thumb_r = Rect::from_center_size(pos2(fill_x, track_y), thumb_sz);
            paint_beveled_cap(
                ui.painter(),
                thumb_r,
                2.2,
                mix_c(palette.text_primary, palette.border_light, 0.24),
                mix_c(palette.bg_surface, palette.text_muted, 0.42),
                palette.border_light,
                palette.text_primary,
                palette.border_dark,
            );
            ui.painter().line_segment(
                [
                    pos2(thumb_r.center().x, thumb_r.top() + 2.0),
                    pos2(thumb_r.center().x, thumb_r.bottom() - 2.0),
                ],
                Stroke::new(0.75, alpha_c(palette.border_dark, 175)),
            );
        }
        _ => {
            ui.painter().rect_filled(rect, 3.5, palette.bg_well);
            let fill_r = Rect::from_min_max(
                rect.min,
                pos2(rect.left() + rect.width() * frac, rect.bottom()),
            );
            ui.painter().rect_filled(fill_r, 3.5, palette.accent);
            ui.painter().rect_stroke(
                rect,
                3.5,
                Stroke::new(0.85, palette.border_subtle()),
                StrokeKind::Inside,
            );
        }
    }
    changed
}

/// Rect-bounded meter gauge (`"vertical-tube"` or horizontal segmented bar).
#[allow(clippy::too_many_arguments)]
pub fn meter_gauge_in_rect(
    ui: &mut Ui,
    rect: Rect,
    label: &str,
    normalized_level: f32,
    peak_hold: f32,
    segments: usize,
    orientation: Option<&str>,
    readout_text: Option<&str>,
    palette: &WidgetStylePalette,
) {
    let level = normalized_level.clamp(0.0, 1.0);
    let peak = peak_hold.clamp(level, 1.0);
    if orientation == Some("vertical-tube") {
        let mut tube_top = rect.top();
        if let Some(readout) = readout_text {
            ui.painter().text(
                pos2(rect.center().x, rect.top() + 5.0),
                Align2::CENTER_CENTER,
                readout,
                FontId::proportional(palette.fs(8.4)),
                palette.text_primary,
            );
            tube_top += 12.0;
        }
        let tube_w = (rect.width() * 0.54).clamp(14.0, 22.0);
        let tube_r = Rect::from_min_max(
            pos2(rect.center().x - tube_w * 0.5, tube_top),
            pos2(rect.center().x + tube_w * 0.5, rect.bottom()),
        );
        if tube_r.height() < 12.0 {
            return;
        }
        ui.painter().rect_filled(tube_r, 4.5, palette.bg_well);
        let fill_h = (tube_r.height() - 4.0) * level;
        if fill_h > 2.0 {
            let fill_r = Rect::from_min_max(
                pos2(tube_r.left() + 2.0, tube_r.bottom() - 2.0 - fill_h),
                pos2(tube_r.right() - 2.0, tube_r.bottom() - 2.0),
            );
            paint_soft_glow(ui.painter(), fill_r, 3.0, palette.accent, 84);
            paint_vgrad_box(
                ui.painter(),
                fill_r,
                2.5,
                palette.active_top(),
                palette.active_bottom(),
            );
            ui.painter().line_segment(
                [fill_r.left_top(), fill_r.right_top()],
                Stroke::new(1.3, mix_c(palette.accent_glow, palette.text_primary, 0.38)),
            );
        }
        ui.painter().line_segment(
            [
                pos2(tube_r.right() - 2.5, tube_r.top() + 5.0),
                pos2(tube_r.right() - 2.5, tube_r.bottom() - 5.0),
            ],
            Stroke::new(1.0, alpha_c(palette.secondary_accent, 84)),
        );
        ui.painter().rect_stroke(
            tube_r,
            4.5,
            Stroke::new(0.85, palette.border_subtle()),
            StrokeKind::Inside,
        );
    } else {
        let segs = segments.clamp(4, 32);
        ui.painter().rect_filled(rect, 3.5, palette.bg_well);
        ui.painter().rect_stroke(
            rect,
            3.5,
            Stroke::new(0.85, palette.border_subtle()),
            StrokeKind::Inside,
        );
        let label_w = if label.is_empty() {
            6.0
        } else {
            58.0_f32.min(rect.width() * 0.35)
        };
        if !label.is_empty() {
            ui.painter().text(
                pos2(rect.left() + 6.0, rect.center().y),
                Align2::LEFT_CENTER,
                label,
                FontId::proportional(palette.fs(9.4)),
                palette.text_muted,
            );
        }
        let bar_rect = Rect::from_min_max(
            pos2(rect.left() + label_w, rect.top() + 4.0),
            pos2(rect.right() - 6.0, rect.bottom() - 4.0),
        );
        let gap = 2.0;
        let seg_w =
            ((bar_rect.width() - gap * (segs.saturating_sub(1) as f32)) / segs as f32).max(2.0);
        let peak_idx = ((peak * segs as f32).ceil() as usize).saturating_sub(1);
        for i in 0..segs {
            let thresh = (i + 1) as f32 / segs as f32;
            let active = level >= thresh - (0.5 / segs as f32);
            let is_peak = peak > 0.01 && i == peak_idx;
            let seg_color = if active || is_peak {
                if thresh > 0.85 {
                    mix_c(palette.accent_glow, palette.danger_peak, 0.72)
                } else if thresh > 0.65 {
                    palette.accent_glow
                } else {
                    palette.accent
                }
            } else {
                palette.bg_surface
            };
            let x0 = bar_rect.left() + i as f32 * (seg_w + gap);
            let s_rect =
                Rect::from_min_size(pos2(x0, bar_rect.top()), vec2(seg_w, bar_rect.height()));
            ui.painter().rect_filled(s_rect, 1.5, seg_color);
        }
    }
}

/// Rect-bounded clickable telemetry/groove sparkline card (`ui.sparkline_card`).
#[allow(clippy::too_many_arguments)]
pub fn sparkline_card_in_rect(
    ui: &mut Ui,
    rect: Rect,
    id_salt: &str,
    title: &str,
    value_label: &str,
    samples: &[f32],
    selected: bool,
    palette: &WidgetStylePalette,
) -> bool {
    if rect.width() < 24.0 || rect.height() < 16.0 {
        return false;
    }
    let resp = ui.interact(
        rect,
        ui.make_persistent_id((id_salt, "spcard")),
        Sense::click(),
    );
    if selected {
        paint_soft_glow(ui.painter(), rect, 4.5, palette.accent, 84);
        paint_beveled_cap(
            ui.painter(),
            rect,
            4.5,
            palette.brass_tint_top(),
            palette.brass_tint_bottom(),
            palette.border_active(),
            palette.accent_glow,
            palette.border_dark,
        );
    } else {
        paint_beveled_cap(
            ui.painter(),
            rect,
            4.5,
            if resp.hovered() {
                palette.card_hover_top()
            } else {
                palette.card_top()
            },
            palette.card_bottom(),
            palette.border_subtle(),
            palette.border_light,
            palette.border_dark,
        );
    }

    let text_x = rect.left() + 6.0;
    ui.painter().text(
        pos2(text_x, rect.top() + rect.height() * 0.34),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(palette.fs(8.3)),
        if selected {
            palette.accent_glow
        } else {
            palette.text_primary
        },
    );
    ui.painter().text(
        pos2(text_x, rect.top() + rect.height() * 0.68),
        Align2::LEFT_CENTER,
        value_label,
        FontId::proportional(palette.fs(7.5)),
        palette.text_muted,
    );

    if samples.len() >= 2 {
        let plot = Rect::from_min_max(
            pos2(rect.left() + rect.width() * 0.63, rect.top() + 5.0),
            pos2(rect.right() - 5.0, rect.bottom() - 5.0),
        );
        ui.painter().rect_filled(plot, 2.5, palette.bg_well);
        ui.painter().rect_stroke(
            plot,
            2.5,
            Stroke::new(0.65, mix_c(palette.bg_surface, palette.border_light, 0.38)),
            StrokeKind::Inside,
        );
        let inner = plot.shrink(2.5);
        let min_v = samples.iter().copied().fold(f32::INFINITY, f32::min);
        let max_v = samples.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let span = (max_v - min_v).max(1e-4);
        let pts: Vec<Pos2> = samples
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let u = i as f32 / (samples.len() - 1) as f32;
                let v = ((*s - min_v) / span).clamp(0.0, 1.0);
                pos2(
                    inner.left() + u * inner.width(),
                    inner.bottom() - v * inner.height(),
                )
            })
            .collect();
        let mut mesh = Mesh::default();
        let top_fill = alpha_c(palette.accent, if selected { 90 } else { 48 });
        let bot_fill = alpha_c(palette.accent, 4);
        for (i, p) in pts.iter().enumerate() {
            mesh.vertices.push(Vertex {
                pos: *p,
                uv: Pos2::ZERO,
                color: top_fill,
            });
            mesh.vertices.push(Vertex {
                pos: pos2(p.x, inner.bottom()),
                uv: Pos2::ZERO,
                color: bot_fill,
            });
            if i > 0 {
                let b = ((i - 1) * 2) as u32;
                mesh.add_triangle(b, b + 1, b + 2);
                mesh.add_triangle(b + 1, b + 3, b + 2);
            }
        }
        ui.painter().add(Shape::mesh(mesh));
        ui.painter().add(Shape::line(
            pts.clone(),
            Stroke::new(2.3, alpha_c(palette.accent, 60)),
        ));
        ui.painter()
            .add(Shape::line(pts, Stroke::new(1.1, palette.accent_glow)));
    }
    resp.clicked()
}

/// Rect-bounded 1..=3 octave sculpted piano keyboard (`ui.piano_keyboard`).
#[allow(clippy::too_many_arguments)]
pub fn piano_keyboard_in_rect(
    ui: &mut Ui,
    rect: Rect,
    id_salt: &str,
    start_midi: u8,
    octaves: u8,
    active_notes: &mut BTreeSet<u8>,
    show_octave_labels: bool,
    palette: &WidgetStylePalette,
) -> Option<u8> {
    if rect.width() < 32.0 || rect.height() < 20.0 {
        return None;
    }
    let octs = octaves.clamp(1, 3);
    let white_count = usize::from(octs) * 7;
    let white_w = rect.width() / white_count as f32;
    let key_h = rect.height();
    let white_offsets = [0u8, 2, 4, 5, 7, 9, 11];
    let black_slots: [(usize, u8); 5] = [(0, 1), (1, 3), (3, 6), (4, 8), (5, 10)];
    let mut toggled = None;

    // Recessed keybed trough + crisp keyway separation
    ui.painter()
        .rect_filled(rect, 3.0, mix_c(palette.border_dark, palette.bg_well, 0.5));
    let w_top_norm = palette.key_white_top();
    let w_bot_norm = palette.key_white_bottom();
    let w_top_hover = mix_c(w_top_norm, Color32::WHITE, 0.50);
    let w_lip_col = mix_c(w_top_norm, Color32::WHITE, 0.65);
    let w_lip_bot = mix_c(w_bot_norm, palette.text_muted, 0.24);
    let w_active_top = mix_c(palette.accent_glow, Color32::WHITE, 0.28);
    let w_active_bot = mix_c(palette.accent, palette.accent_glow, 0.55);
    let w_active_lip = mix_c(palette.accent_glow, Color32::WHITE, 0.38);

    for oct in 0..usize::from(octs) {
        let base = start_midi.saturating_add((oct * 12) as u8);
        for (wi, &semi) in white_offsets.iter().enumerate() {
            let midi = base.saturating_add(semi);
            let x = rect.left() + (oct * 7 + wi) as f32 * white_w;
            let krect = Rect::from_min_size(
                pos2(x + 0.6, rect.top() + 1.0),
                vec2((white_w - 1.5).max(3.0), (key_h - 2.0).max(8.0)),
            );
            let resp = ui.interact(
                krect,
                ui.make_persistent_id((id_salt, "wkey", midi)),
                Sense::click(),
            );
            let active = active_notes.contains(&midi);
            let front_h = (krect.height() * 0.13).clamp(5.0, 12.0);
            let body_r = Rect::from_min_max(
                krect.min,
                pos2(krect.max.x, (krect.max.y - front_h).max(krect.top() + 4.0)),
            );
            let lip_r = Rect::from_min_max(
                pos2(krect.min.x, body_r.max.y),
                pos2(krect.max.x, (krect.max.y - 1.8).max(body_r.max.y + 1.0)),
            );
            if active {
                paint_soft_glow(ui.painter(), krect, 2.5, palette.accent_glow, 78);
                paint_vgrad_box(ui.painter(), body_r, 1.5, w_active_top, w_active_bot);
                paint_vgrad_box(
                    ui.painter(),
                    lip_r,
                    1.5,
                    w_active_lip,
                    mix_c(w_active_bot, palette.border_dark, 0.25),
                );
                ui.painter().rect_stroke(
                    krect,
                    2.0,
                    Stroke::new(0.85, mix_c(palette.accent_glow, palette.text_primary, 0.25)),
                    StrokeKind::Inside,
                );
            } else {
                paint_vgrad_box(
                    ui.painter(),
                    body_r,
                    1.5,
                    if resp.hovered() {
                        w_top_hover
                    } else {
                        w_top_norm
                    },
                    w_bot_norm,
                );
                // Sculpted 3D front key lip catching overhead light
                paint_vgrad_box(ui.painter(), lip_r, 1.5, w_lip_col, w_lip_bot);
                ui.painter().rect_stroke(
                    krect,
                    2.0,
                    Stroke::new(0.9, mix_c(palette.border_dark, palette.text_muted, 0.28)),
                    StrokeKind::Inside,
                );
                // Left satin edge highlight + right 3D convex bevel shadow
                ui.painter().line_segment(
                    [
                        pos2(krect.left() + 1.2, krect.top() + 5.0),
                        pos2(krect.left() + 1.2, krect.bottom() - 3.0),
                    ],
                    Stroke::new(0.8, alpha_c(Color32::WHITE, 115)),
                );
                ui.painter().line_segment(
                    [
                        pos2(krect.right() - 1.2, krect.top() + 5.0),
                        pos2(krect.right() - 1.2, krect.bottom() - 3.0),
                    ],
                    Stroke::new(0.8, alpha_c(palette.border_dark, 40)),
                );
                // Crisp horizontal specular rim just above front lip chamfer
                ui.painter().line_segment(
                    [
                        pos2(lip_r.left() + 1.5, lip_r.top() + 0.5),
                        pos2(lip_r.right() - 1.5, lip_r.top() + 0.5),
                    ],
                    Stroke::new(0.75, alpha_c(Color32::WHITE, 165)),
                );
            }
            if show_octave_labels && wi == 0 {
                let oct_num = (midi / 12).saturating_sub(2);
                ui.painter().text(
                    pos2(
                        krect.left() + 4.0,
                        lip_r.center().y.min(krect.bottom() - 6.0),
                    ),
                    Align2::LEFT_CENTER,
                    format!("C{oct_num}"),
                    FontId::proportional(palette.fs(8.0)),
                    if active {
                        palette.text_on_accent
                    } else {
                        mix_c(palette.border_dark, palette.bg_surface, 0.45)
                    },
                );
            }
            if resp.clicked() {
                if active {
                    active_notes.remove(&midi);
                } else {
                    active_notes.insert(midi);
                }
                toggled = Some(midi);
            }
        }
    }

    let b_top_norm = palette.key_black_top();
    let b_bot_norm = palette.key_black_bottom();
    let b_top_hover = mix_c(b_top_norm, palette.border_light, 0.25);

    for oct in 0..usize::from(octs) {
        let base = start_midi.saturating_add((oct * 12) as u8);
        for &(after_white, semi) in &black_slots {
            let midi = base.saturating_add(semi);
            let bw = (white_w * 0.56).max(4.0);
            let x = rect.left() + (oct * 7 + after_white) as f32 * white_w + white_w - bw * 0.5;
            let brect = Rect::from_min_size(pos2(x, rect.top() + 1.0), vec2(bw, key_h * 0.58));
            let resp = ui.interact(
                brect,
                ui.make_persistent_id((id_salt, "bkey", midi)),
                Sense::click(),
            );
            // Softened cast shadow onto adjacent bright keys beneath & right of each black key
            ui.painter().rect_filled(
                brect.translate(vec2(2.0, 2.5)),
                2.0,
                alpha_c(palette.border_dark, 82),
            );
            let active = active_notes.contains(&midi);
            if active {
                paint_soft_glow(ui.painter(), brect, 2.0, palette.accent_glow, 70);
                paint_beveled_cap(
                    ui.painter(),
                    brect,
                    2.0,
                    w_active_top,
                    w_active_bot,
                    palette.accent_glow,
                    palette.text_primary,
                    palette.border_dark,
                );
            } else {
                paint_vgrad_box(
                    ui.painter(),
                    brect,
                    2.0,
                    if resp.hovered() {
                        b_top_hover
                    } else {
                        b_top_norm
                    },
                    b_bot_norm,
                );
                // Glossy raised ebony plateau + tapered lower chamfer bevel catching studio light
                let slope_h = (brect.height() * 0.14).clamp(4.0, 9.0);
                let cap_r = Rect::from_min_max(
                    pos2(brect.left() + 2.0, brect.top() + 2.0),
                    pos2(
                        brect.right() - 2.0,
                        (brect.bottom() - slope_h).max(brect.top() + 6.0),
                    ),
                );
                if cap_r.width() > 2.0 && cap_r.height() > 6.0 {
                    paint_vgrad_box(
                        ui.painter(),
                        cap_r,
                        1.5,
                        mix_c(b_top_norm, palette.border_light, 0.24),
                        b_bot_norm,
                    );
                }
                let slope_r = Rect::from_min_max(
                    pos2(brect.left() + 1.5, cap_r.bottom()),
                    pos2(brect.right() - 1.5, brect.bottom() - 1.2),
                );
                if slope_r.height() >= 2.0 {
                    paint_vgrad_box(
                        ui.painter(),
                        slope_r,
                        1.2,
                        mix_c(b_top_norm, palette.border_light, 0.38),
                        b_bot_norm,
                    );
                }
                ui.painter().rect_stroke(
                    brect,
                    2.0,
                    Stroke::new(0.8, palette.border_subtle()),
                    StrokeKind::Inside,
                );
                ui.painter().line_segment(
                    [
                        pos2(brect.left() + 2.0, brect.top() + 1.5),
                        pos2(brect.right() - 2.0, brect.top() + 1.5),
                    ],
                    Stroke::new(0.75, alpha_c(palette.text_primary, 64)),
                );
            }
            if resp.clicked() {
                if active {
                    active_notes.remove(&midi);
                } else {
                    active_notes.insert(midi);
                }
                toggled = Some(midi);
            }
        }
    }

    // Smooth 2-step top keybed ambient-occlusion shadow cast across all keys
    let shadow_top = Rect::from_min_max(
        rect.min,
        pos2(rect.max.x, (rect.top() + 2.5).min(rect.bottom())),
    );
    ui.painter()
        .rect_filled(shadow_top, 0.0, alpha_c(palette.border_dark, 90));
    let shadow_falloff = Rect::from_min_max(
        pos2(rect.left(), shadow_top.bottom()),
        pos2(rect.max.x, (rect.top() + 5.5).min(rect.bottom())),
    );
    ui.painter()
        .rect_filled(shadow_falloff, 0.0, alpha_c(palette.border_dark, 36));
    toggled
}

/// Rect-bounded vertical cylindrical pitch/mod wheel (`ui.wheel_control`).
#[allow(clippy::too_many_arguments)]
pub fn wheel_control_in_rect(
    ui: &mut Ui,
    rect: Rect,
    id_salt: &str,
    label: &str,
    value: &mut f32,
    spring_return: bool,
    readout_text: Option<&str>,
    palette: &WidgetStylePalette,
) -> bool {
    if rect.width() < 12.0 || rect.height() < 24.0 {
        return false;
    }
    *value = value.clamp(-1.0, 1.0);
    let mut changed = false;
    let footer_h = 20.0_f32;
    let wheel_rect = Rect::from_min_max(
        rect.min,
        pos2(
            rect.right(),
            (rect.bottom() - footer_h).max(rect.top() + 14.0),
        ),
    );
    let resp = ui.interact(
        wheel_rect,
        ui.make_persistent_id((id_salt, "wctrl")),
        Sense::click_and_drag(),
    );
    if resp.dragged() {
        let next = (*value - resp.drag_delta().y / (wheel_rect.height() * 0.45)).clamp(-1.0, 1.0);
        if (next - *value).abs() > 1e-4 {
            *value = next;
            changed = true;
        }
    } else if spring_return && !resp.is_pointer_button_down_on() && value.abs() > 1e-4 {
        *value = 0.0;
        changed = true;
    }
    accessible_wheel_slider(ui, &resp, ui.is_enabled(), *value, label);

    // Chrome/machined bezel housing around dark recessed wheel slot
    paint_vgrad_box(
        ui.painter(),
        wheel_rect,
        3.5,
        mix_c(palette.border_light, palette.text_primary, 0.14),
        mix_c(palette.bg_surface, palette.border_dark, 0.55),
    );
    ui.painter().rect_stroke(
        wheel_rect,
        3.5,
        Stroke::new(0.9, mix_c(palette.border_light, palette.text_primary, 0.22)),
        StrokeKind::Inside,
    );
    let slot = wheel_rect.shrink(1.8);
    ui.painter().rect_filled(slot, 2.5, palette.bg_well);
    let drum = slot.shrink(1.6);
    // Cylindrical drum shading: dark top -> bright curved studio apex -> dark bottom
    let top_half = Rect::from_min_max(drum.min, pos2(drum.max.x, drum.center().y));
    let bot_half = Rect::from_min_max(pos2(drum.min.x, drum.center().y), drum.max);
    let drum_edge = palette.border_dark;
    let drum_mid = mix_c(palette.bg_surface, palette.text_primary, 0.28);
    paint_vgrad_box(ui.painter(), top_half, 1.8, drum_edge, drum_mid);
    paint_vgrad_box(ui.painter(), bot_half, 1.8, drum_mid, drum_edge);

    // Subtle horizontal knurling ridges + satin center sheen strip across cylinder curve
    let ticks = 12usize;
    for t in 1..ticks {
        let ty = drum.top() + drum.height() * (t as f32 / ticks as f32);
        let dist = ((ty - drum.center().y).abs() / (drum.height() * 0.5)).clamp(0.0, 1.0);
        let alpha = ((1.0 - dist) * 62.0) as u8;
        ui.painter().line_segment(
            [pos2(drum.left() + 1.5, ty), pos2(drum.right() - 1.5, ty)],
            Stroke::new(0.65, alpha_c(palette.text_primary, alpha)),
        );
    }
    let sheen_y = drum.center().y - drum.height() * 0.12;
    ui.painter().line_segment(
        [
            pos2(drum.left() + 2.0, sheen_y),
            pos2(drum.right() - 2.0, sheen_y),
        ],
        Stroke::new(1.1, alpha_c(palette.text_primary, 75)),
    );

    // Glowing brass position indicator notch with ambient halo
    let thumb_y = drum.center().y - (*value) * (drum.height() * 0.34);
    let notch = Rect::from_center_size(
        pos2(drum.center().x, thumb_y),
        vec2((drum.width() - 2.0).max(4.0), 3.6),
    );
    paint_soft_glow(ui.painter(), notch, 1.5, palette.accent, 92);
    ui.painter().rect_filled(notch, 1.2, palette.accent_glow);

    ui.painter().text(
        pos2(rect.center().x, wheel_rect.bottom() + 6.0),
        Align2::CENTER_CENTER,
        label,
        FontId::proportional(palette.fs(7.8)),
        palette.text_muted,
    );
    let r_txt = readout_text
        .map(str::to_owned)
        .unwrap_or_else(|| format!("{:+.1}", *value));
    ui.painter().text(
        pos2(rect.center().x, wheel_rect.bottom() + 15.0),
        Align2::CENTER_CENTER,
        r_txt,
        FontId::proportional(palette.fs(7.8)),
        palette.text_primary,
    );
    changed
}

/// Borrowed item entry `(label, optional_right_meta)` for [`grouped_list_in_rect`].
pub type GroupedListItemRef<'a> = (&'a str, Option<&'a str>);

/// Borrowed section entry `(heading, items)` for [`grouped_list_in_rect`].
pub type GroupedListSectionRef<'a> = (&'a str, &'a [GroupedListItemRef<'a>]);

/// Rect-bounded sectioned selectable list (`ui.grouped_list`).
pub fn grouped_list_in_rect(
    ui: &mut Ui,
    rect: Rect,
    id_salt: &str,
    groups: &[GroupedListSectionRef<'_>],
    selected: &mut Option<String>,
    palette: &WidgetStylePalette,
) -> bool {
    if rect.width() < 24.0 || rect.height() < 20.0 {
        return false;
    }
    let mut changed = false;
    let clip_ui_painter = ui.painter().with_clip_rect(rect);
    let mut y = rect.top() + 2.0;
    let total_rows: usize = groups.iter().map(|(_, items)| items.len() + 1).sum();
    let step_h = (rect.height() / total_rows.max(1) as f32).clamp(11.5, 16.0);
    let heading_col = mix_c(palette.text_muted, palette.bg_surface, 0.25);

    for (g_idx, (header, items)) in groups.iter().enumerate() {
        if y + 10.0 > rect.bottom() {
            break;
        }
        clip_ui_painter.text(
            pos2(rect.left() + 4.0, y + step_h * 0.45),
            Align2::LEFT_CENTER,
            *header,
            FontId::proportional(palette.fs(8.1)),
            heading_col,
        );
        y += step_h * 0.92;
        for (i_idx, (item, meta)) in items.iter().enumerate() {
            if y + step_h > rect.bottom() + 2.0 {
                break;
            }
            let row_r = Rect::from_min_size(
                pos2(rect.left() + 2.0, y),
                vec2(rect.width() - 4.0, step_h - 1.0),
            );
            let resp = ui.interact(
                row_r,
                ui.make_persistent_id((id_salt, "glist", g_idx, i_idx)),
                Sense::click(),
            );
            let is_sel = selected.as_deref() == Some(*item);
            if is_sel {
                paint_vgrad_box(
                    &clip_ui_painter,
                    row_r,
                    2.8,
                    palette.brass_tint_top(),
                    palette.brass_tint_bottom(),
                );
                clip_ui_painter.rect_stroke(
                    row_r,
                    2.8,
                    Stroke::new(0.9, palette.border_active()),
                    StrokeKind::Inside,
                );
            } else if resp.hovered() {
                clip_ui_painter.rect_filled(row_r, 2.8, palette.bg_hover);
            }
            clip_ui_painter.text(
                pos2(row_r.left() + 5.0, row_r.center().y),
                Align2::LEFT_CENTER,
                *item,
                FontId::proportional(palette.fs(8.9)),
                if is_sel {
                    palette.accent_glow
                } else {
                    palette.text_primary
                },
            );
            if let Some(m) = meta {
                clip_ui_painter.text(
                    pos2(row_r.right() - 5.0, row_r.center().y),
                    Align2::RIGHT_CENTER,
                    *m,
                    FontId::proportional(palette.fs(7.6)),
                    if is_sel {
                        mix_c(palette.accent_glow, palette.accent, 0.35)
                    } else {
                        palette.text_muted
                    },
                );
            }
            if resp.clicked() && !is_sel {
                *selected = Some((*item).to_owned());
                changed = true;
            }
            y += step_h;
        }
    }
    changed
}

/// Rect-bounded compact combobox/dropdown (`ui.combobox`).
pub fn combobox_in_rect(
    ui: &mut Ui,
    rect: Rect,
    id_salt: &str,
    options: &[&str],
    selected: &mut String,
    palette: &WidgetStylePalette,
) -> bool {
    if rect.width() < 24.0 || rect.height() < 14.0 {
        return false;
    }
    paint_vgrad_box(
        ui.painter(),
        rect,
        3.5,
        palette.card_top(),
        palette.card_bottom(),
    );
    ui.painter().rect_stroke(
        rect,
        3.5,
        Stroke::new(0.85, palette.border_subtle()),
        StrokeKind::Inside,
    );
    ui.painter().text(
        pos2(rect.left() + 7.0, rect.center().y),
        Align2::LEFT_CENTER,
        selected.as_str(),
        FontId::proportional(palette.fs(9.0)),
        palette.text_primary,
    );
    let ax = rect.right() - 9.0;
    let ay = rect.center().y;
    ui.painter().add(Shape::convex_polygon(
        vec![
            pos2(ax - 3.0, ay - 1.5),
            pos2(ax + 3.0, ay - 1.5),
            pos2(ax, ay + 2.5),
        ],
        palette.text_muted,
        Stroke::NONE,
    ));
    let popup_id = ui.make_persistent_id((id_salt, "cb"));
    let resp = ui.interact(rect, popup_id, Sense::click());
    if resp.clicked() {
        egui::Popup::toggle_id(ui.ctx(), popup_id);
    }
    // No label parameter here, so the selected value is both the
    // accessible name and the current text value (the same shape
    // `themed_dropdown` exposes).
    let enabled = ui.is_enabled();
    let expanded = egui::Popup::is_id_open(ui.ctx(), popup_id);
    resp.widget_info(|| {
        let mut info = WidgetInfo::labeled(Role::ComboBox, enabled, selected.as_str());
        info.current_text_value = Some(selected.clone());
        info
    });
    ui.ctx().accesskit_node_builder(resp.id, |node| {
        node.set_expanded(expanded);
    });
    let mut changed = false;
    egui::Popup::menu(&resp).id(popup_id).show(|ui| {
        for opt in options {
            if ui.selectable_label(selected == *opt, *opt).clicked() {
                *selected = (*opt).to_owned();
                changed = true;
            }
        }
    });
    changed
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raster::Rasterizer;
    use egui::Vec2;

    #[test]
    fn all_nine_cuivre_widgets_render_and_produce_visible_pixels_headlessly() {
        let ctx = egui::Context::default();
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 420.0));

        let mut seg = 1usize;
        let mut chips = BTreeSet::from(["Analog".to_owned()]);
        let mut slider = 0.65_f32;
        let mut notes = BTreeSet::from([60u8, 64u8, 67u8]);
        let mut wheel = 0.35_f32;
        let mut list_sel = Some("Brass Pad".to_owned());
        let mut filter = String::new();
        let mut combo_sel = "CUIVRE Dark".to_owned();

        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(rect),
                ..Default::default()
            },
            &mut |ui: &mut Ui| {
                ui.vertical(|ui| {
                    segmented_control(ui, "seg", &["Off", "Amber", "Studio"], &mut seg);
                    chip_filter(ui, "chips", &["Analog", "Brass", "Warm"], &mut chips);
                    slider_bar(ui, "drive", "Drive", &mut slider, 0.0..=1.0, "%");
                    meter_gauge(ui, "OUT", 0.72, 0.88, 16);
                    sparkline_card(ui, "LUFS", "-11.4", &[0.2, 0.5, 0.8, 0.65, 0.78]);
                    piano_keyboard(ui, "kbd", 60, 1, &mut notes);
                    wheel_control(ui, "mod", "MOD", &mut wheel, false);
                    grouped_list(
                        ui,
                        "presets",
                        &[("Synth", &["Brass Pad", "Glass Bell"])],
                        &mut list_sel,
                    );
                    combobox(
                        ui,
                        "theme",
                        "Theme",
                        &["CUIVRE Dark", "Obsidian"],
                        &mut filter,
                        &mut combo_sel,
                    );
                });
            },
        );

        let mut raster = Rasterizer::default();
        raster.update(&out.textures_delta).unwrap();
        let jobs = ctx.tessellate(std::mem::take(&mut out.shapes), 1.0);
        let mut pixels = vec![0u32; 640 * 420];
        raster.paint(&jobs, 1.0, [640, 420], &mut pixels).unwrap();
        raster.free(&out.textures_delta);
        out.textures_delta.clear();

        let lit = pixels.iter().filter(|&&p| p != 0).count();
        assert!(
            lit > 10_000,
            "expected > 10k painted widget pixels, got {lit}"
        );
    }

    #[test]
    fn widget_style_palette_controls_all_rendered_colors_without_hardcoded_overrides() {
        let render_with_palette = |pal: WidgetStylePalette| -> Vec<u32> {
            let ctx = egui::Context::default();
            let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(420.0, 260.0));
            let mut seg = 0usize;
            let mut slider = 0.72_f32;
            let mut notes = BTreeSet::from([60u8, 64u8]);
            let mut wheel = 0.25_f32;
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(rect),
                    ..Default::default()
                },
                &mut |ui: &mut Ui| {
                    segmented_control_in_rect(
                        ui,
                        Rect::from_min_size(pos2(8.0, 8.0), vec2(200.0, 26.0)),
                        "pseg",
                        None,
                        &["A", "B"],
                        &mut seg,
                        Some("pill"),
                        &pal,
                    );
                    slider_bar_in_rect(
                        ui,
                        Rect::from_min_size(pos2(8.0, 40.0), vec2(200.0, 28.0)),
                        "pslid",
                        "Tempo",
                        &mut slider,
                        0.0..=1.0,
                        "%",
                        Some("inline-track"),
                        &pal,
                    );
                    meter_gauge_in_rect(
                        ui,
                        Rect::from_min_size(pos2(220.0, 8.0), vec2(180.0, 26.0)),
                        "Peak",
                        0.95,
                        0.98,
                        12,
                        Some("horizontal"),
                        None,
                        &pal,
                    );
                    piano_keyboard_in_rect(
                        ui,
                        Rect::from_min_size(pos2(8.0, 76.0), vec2(320.0, 96.0)),
                        "pkbd",
                        60,
                        1,
                        &mut notes,
                        true,
                        &pal,
                    );
                    wheel_control_in_rect(
                        ui,
                        Rect::from_min_size(pos2(336.0, 76.0), vec2(44.0, 96.0)),
                        "pwhl",
                        "MOD",
                        &mut wheel,
                        false,
                        None,
                        &pal,
                    );
                },
            );
            let mut raster = Rasterizer::default();
            raster.update(&out.textures_delta).unwrap();
            let jobs = ctx.tessellate(std::mem::take(&mut out.shapes), 1.0);
            let mut pixels = vec![0u32; 420 * 260];
            raster.paint(&jobs, 1.0, [420, 260], &mut pixels).unwrap();
            raster.free(&out.textures_delta);
            out.textures_delta.clear();
            pixels
        };

        let warm_amber = WidgetStylePalette::default();
        let cool_cyan = WidgetStylePalette {
            bg_base: Color32::from_rgb(10, 22, 32),
            bg_surface: Color32::from_rgb(24, 52, 74),
            bg_well: Color32::from_rgb(6, 14, 22),
            bg_hover: Color32::from_rgb(42, 82, 112),
            border_dark: Color32::from_rgb(4, 10, 16),
            border_light: Color32::from_rgb(92, 160, 200),
            accent: Color32::from_rgb(40, 210, 225),
            accent_glow: Color32::from_rgb(130, 245, 255),
            secondary_accent: Color32::from_rgb(240, 190, 70),
            danger_peak: Color32::from_rgb(255, 60, 190),
            text_primary: Color32::from_rgb(220, 246, 255),
            text_muted: Color32::from_rgb(130, 175, 200),
            text_on_accent: Color32::from_rgb(8, 20, 28),
            ..WidgetStylePalette::default()
        };

        let img_a = render_with_palette(warm_amber);
        let img_b = render_with_palette(cool_cyan);
        let diff_pixels = img_a
            .iter()
            .zip(img_b.iter())
            .filter(|(a, b)| a != b)
            .count();
        assert!(
            diff_pixels > 20_000,
            "palette swap must propagate across painted widgets without hardcoded overrides, got {diff_pixels}"
        );
    }

    #[test]
    fn key_white_top_preserves_high_luminance_and_theme_tint() {
        let dark_pal = WidgetStylePalette {
            text_primary: Color32::from_rgb(0xae, 0xb6, 0xc3),
            text_muted: Color32::from_rgb(0x53, 0x5e, 0x72),
            ..WidgetStylePalette::default()
        };
        let top = dark_pal.key_white_top();
        let luma =
            0.2126 * f32::from(top.r()) + 0.7152 * f32::from(top.g()) + 0.0722 * f32::from(top.b());
        assert!(
            luma >= 220.0,
            "dark-mode key_white_top must maintain crisp high luminance (>= 220), got {luma:.1} ({top:?})"
        );

        let warm_pal = WidgetStylePalette {
            text_primary: Color32::from_rgb(0xff, 0xd8, 0x90),
            ..dark_pal
        };
        assert_ne!(
            top,
            warm_pal.key_white_top(),
            "key_white_top must reflect theme text_primary tint changes"
        );
    }

    /// Render one headless frame with AccessKit enabled and return its nodes.
    /// Headless tree assertions only: live spoken screen-reader verification
    /// is still open (DD-12), so nothing here claims it.
    fn accesskit_nodes(mut run: impl FnMut(&mut Ui)) -> Vec<(accesskit::NodeId, accesskit::Node)> {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(640.0, 420.0));
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(rect),
                focused: true,
                ..Default::default()
            },
            &mut run,
        );
        out.textures_delta.clear();
        out.platform_output
            .accesskit_update
            .expect("AccessKit tree update")
            .nodes
    }

    fn find_node<'a>(
        nodes: &'a [(accesskit::NodeId, accesskit::Node)],
        role: accesskit::Role,
        label: &str,
    ) -> &'a accesskit::Node {
        nodes
            .iter()
            .map(|(_, node)| node)
            .find(|node| node.role() == role && node.label() == Some(label))
            .unwrap_or_else(|| panic!("no {role:?} node labelled {label:?} in {nodes:?}"))
    }

    #[test]
    fn segmented_control_and_chip_filter_expose_name_and_state_to_accesskit() {
        let mut seg = 1usize;
        let mut chips = BTreeSet::from(["Analog".to_owned()]);
        let nodes = accesskit_nodes(|ui| {
            segmented_control(ui, "seg", &["Off", "Amber", "Studio"], &mut seg);
            chip_filter(ui, "chips", &["Analog", "Brass"], &mut chips);
        });
        // Segments: radio buttons named by option, selected one checked.
        assert_eq!(
            find_node(&nodes, accesskit::Role::RadioButton, "Amber").toggled(),
            Some(accesskit::Toggled::True)
        );
        assert_eq!(
            find_node(&nodes, accesskit::Role::RadioButton, "Off").toggled(),
            Some(accesskit::Toggled::False)
        );
        // Chips: checkboxes named by chip, active one checked.
        assert_eq!(
            find_node(&nodes, accesskit::Role::CheckBox, "Analog").toggled(),
            Some(accesskit::Toggled::True)
        );
        assert_eq!(
            find_node(&nodes, accesskit::Role::CheckBox, "Brass").toggled(),
            Some(accesskit::Toggled::False)
        );
    }

    #[test]
    fn wheel_control_exposes_slider_name_value_and_range_to_accesskit() {
        let mut wheel = 0.35_f32;
        let nodes = accesskit_nodes(|ui| {
            wheel_control(ui, "mod", "MOD", &mut wheel, false);
        });
        let slider = find_node(&nodes, accesskit::Role::Slider, "MOD");
        assert_eq!(slider.numeric_value(), Some(f64::from(0.35_f32)));
        assert_eq!(slider.min_numeric_value(), Some(-1.0));
        assert_eq!(slider.max_numeric_value(), Some(1.0));
        assert_eq!(slider.orientation(), Some(accesskit::Orientation::Vertical));
        assert!(!slider.is_disabled());
    }

    #[test]
    fn combobox_exposes_editable_combobox_and_selected_option_to_accesskit() {
        let mut filter = String::new();
        let mut selected = "Obsidian".to_owned();
        let nodes = accesskit_nodes(|ui| {
            combobox(
                ui,
                "theme",
                "Theme",
                &["CUIVRE Dark", "Obsidian"],
                &mut filter,
                &mut selected,
            );
        });
        // The filter field is an editable combobox named by its visible
        // label (via labelled_by, so the name resolves to the "Theme"
        // label node rather than a duplicated string).
        let combo = nodes
            .iter()
            .map(|(_, node)| node)
            .find(|node| node.role() == accesskit::Role::EditableComboBox)
            .expect("editable combobox node");
        assert_eq!(combo.is_expanded(), Some(true));
        assert!(
            combo.labelled_by().iter().any(|id| {
                nodes.iter().any(|(node_id, node)| {
                    node_id == id
                        && node.role() == accesskit::Role::Label
                        && (node.value() == Some("Theme") || node.label() == Some("Theme"))
                })
            }),
            "editable combobox should be labelled by the visible Theme label: {combo:?}"
        );
        // Options are list-box options; the selected one reports selected
        // (not merely toggled/checked).
        let chosen = find_node(&nodes, accesskit::Role::ListBoxOption, "Obsidian");
        assert_eq!(chosen.is_selected(), Some(true));
        assert_eq!(chosen.toggled(), None);
        let other = find_node(&nodes, accesskit::Role::ListBoxOption, "CUIVRE Dark");
        assert_eq!(other.is_selected(), Some(false));
    }

    #[test]
    fn rect_bounded_cuivre_widgets_expose_name_and_state_to_accesskit() {
        let palette = WidgetStylePalette::default();
        let mut seg = 0usize;
        let mut chips = BTreeSet::from(["Warm".to_owned()]);
        let mut wheel = -0.5_f32;
        let mut combo = "Obsidian".to_owned();
        let nodes = accesskit_nodes(|ui| {
            segmented_control_in_rect(
                ui,
                Rect::from_min_size(pos2(8.0, 8.0), vec2(200.0, 26.0)),
                "rseg",
                None,
                &["A", "B"],
                &mut seg,
                Some("pill"),
                &palette,
            );
            // Single-select chips are exclusive: radio buttons, not checkboxes.
            chip_filter_in_rect(
                ui,
                Rect::from_min_size(pos2(8.0, 44.0), vec2(240.0, 24.0)),
                "rchips",
                &["Warm", "Cool"],
                &mut chips,
                false,
                &palette,
            );
            wheel_control_in_rect(
                ui,
                Rect::from_min_size(pos2(260.0, 8.0), vec2(44.0, 96.0)),
                "rwhl",
                "PITCH",
                &mut wheel,
                false,
                None,
                &palette,
            );
            combobox_in_rect(
                ui,
                Rect::from_min_size(pos2(8.0, 80.0), vec2(180.0, 24.0)),
                "rcombo",
                &["CUIVRE Dark", "Obsidian"],
                &mut combo,
                &palette,
            );
        });
        assert_eq!(
            find_node(&nodes, accesskit::Role::RadioButton, "A").toggled(),
            Some(accesskit::Toggled::True)
        );
        assert_eq!(
            find_node(&nodes, accesskit::Role::RadioButton, "Warm").toggled(),
            Some(accesskit::Toggled::True)
        );
        assert_eq!(
            find_node(&nodes, accesskit::Role::RadioButton, "Cool").toggled(),
            Some(accesskit::Toggled::False)
        );
        let slider = find_node(&nodes, accesskit::Role::Slider, "PITCH");
        assert_eq!(slider.numeric_value(), Some(-0.5));
        assert_eq!(slider.min_numeric_value(), Some(-1.0));
        assert_eq!(slider.max_numeric_value(), Some(1.0));
        let combo_node = find_node(&nodes, accesskit::Role::ComboBox, "Obsidian");
        assert_eq!(combo_node.value(), Some("Obsidian"));
        assert_eq!(combo_node.is_expanded(), Some(false));
    }
}
