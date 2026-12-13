//! Universal themeable egui widget wrappers that route every UI control
//! through `CompiledThemeResources`, preserve native egui interactions and
//! AccessKit semantics, and record explicit `ThemeCoverageReport` telemetry
//! so silent toolkit-default fallbacks are immediately observable.

use crate::compiled_theme::{
    CompiledThemeResources, ComponentCompositionContext, paint_compiled_component_in_context_fast,
};
use doofusdock_core::{TypographyRoleSpec, VisualEmphasis, canonical_themeable_components};
use egui::{
    Align2, Color32, FontId, Id, Key, Pos2, Rect, Response, Role, Sense, Stroke, StrokeKind, Ui,
    Vec2, WidgetInfo, pos2, vec2,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Live coverage snapshot reporting which rendered UI widgets executed the
/// active compiled `ThemeIr` vs fell back to alias components or toolkit defaults.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ThemeCoverageReport {
    pub active_theme_id: Option<String>,
    pub canonical_component_count: usize,
    pub canonical_shell_required_count: usize,
    pub rendered_components: Vec<String>,
    pub themed_components: Vec<String>,
    pub fallback_components: Vec<String>,
    pub unthemed_components: Vec<String>,
    pub rendered_counts: BTreeMap<String, usize>,
    pub themed_counts: BTreeMap<String, usize>,
    pub fallback_counts: BTreeMap<String, usize>,
    pub unthemed_counts: BTreeMap<String, usize>,
    pub component_coverage_ratio: f64,
    pub instance_coverage_ratio: f64,
}

/// Per-frame coverage tracker embedded in `CompiledThemeResources`.
#[derive(Clone, Debug)]
pub struct ThemeCoverageTracker {
    active_theme_id: Option<String>,
    canonical_components: BTreeSet<String>,
    canonical_shell_required_count: usize,
    themed_counts: BTreeMap<String, usize>,
    fallback_counts: BTreeMap<String, usize>,
    unthemed_counts: BTreeMap<String, usize>,
}

impl Default for ThemeCoverageTracker {
    fn default() -> Self {
        Self::new(None)
    }
}

impl ThemeCoverageTracker {
    pub fn new(active_theme_id: Option<String>) -> Self {
        let entries = canonical_themeable_components().unwrap_or_default();
        let canonical_shell_required_count =
            entries.iter().filter(|e| e.required_for_shell).count();
        let canonical_components = entries.into_iter().map(|e| e.component_id).collect();
        Self {
            active_theme_id,
            canonical_components,
            canonical_shell_required_count,
            themed_counts: BTreeMap::new(),
            fallback_counts: BTreeMap::new(),
            unthemed_counts: BTreeMap::new(),
        }
    }

    pub fn set_active_theme_id(&mut self, theme_id: Option<String>) {
        self.active_theme_id = theme_id;
    }

    pub fn begin_frame(&mut self) {
        for count in self.themed_counts.values_mut() {
            *count = 0;
        }
        for count in self.fallback_counts.values_mut() {
            *count = 0;
        }
        for count in self.unthemed_counts.values_mut() {
            *count = 0;
        }
    }

    fn record_count(map: &mut BTreeMap<String, usize>, component_id: &str) {
        if let Some(count) = map.get_mut(component_id) {
            *count += 1;
        } else {
            map.insert(component_id.to_owned(), 1);
        }
    }

    pub fn record_themed(&mut self, component_id: &str) {
        Self::record_count(&mut self.themed_counts, component_id);
    }

    pub fn record_fallback(&mut self, component_id: &str) {
        Self::record_count(&mut self.fallback_counts, component_id);
    }

    pub fn record_unthemed(&mut self, component_id: &str) {
        Self::record_count(&mut self.unthemed_counts, component_id);
    }

    pub fn snapshot(&self) -> ThemeCoverageReport {
        let mut rendered_counts = BTreeMap::new();
        let mut themed_counts = BTreeMap::new();
        let mut fallback_counts = BTreeMap::new();
        let mut unthemed_counts = BTreeMap::new();

        for (k, &v) in &self.themed_counts {
            if v > 0 {
                themed_counts.insert(k.clone(), v);
                *rendered_counts.entry(k.clone()).or_insert(0) += v;
            }
        }
        for (k, &v) in &self.fallback_counts {
            if v > 0 {
                fallback_counts.insert(k.clone(), v);
                *rendered_counts.entry(k.clone()).or_insert(0) += v;
            }
        }
        for (k, &v) in &self.unthemed_counts {
            if v > 0 {
                unthemed_counts.insert(k.clone(), v);
                *rendered_counts.entry(k.clone()).or_insert(0) += v;
            }
        }

        let rendered_components: Vec<String> = rendered_counts.keys().cloned().collect();
        let themed_components: Vec<String> = themed_counts
            .keys()
            .filter(|k| !unthemed_counts.contains_key(*k) && !fallback_counts.contains_key(*k))
            .cloned()
            .collect();
        let fallback_components: Vec<String> = fallback_counts.keys().cloned().collect();
        let unthemed_components: Vec<String> = unthemed_counts.keys().cloned().collect();

        let themed_inst: usize = themed_counts.values().sum();
        let fallback_inst: usize = fallback_counts.values().sum();
        let unthemed_inst: usize = unthemed_counts.values().sum();
        let total_inst = themed_inst + fallback_inst + unthemed_inst;

        let component_coverage_ratio = if rendered_components.is_empty() {
            0.0
        } else {
            themed_components.len() as f64 / rendered_components.len() as f64
        };
        let instance_coverage_ratio = if total_inst == 0 {
            0.0
        } else {
            themed_inst as f64 / total_inst as f64
        };

        ThemeCoverageReport {
            active_theme_id: self.active_theme_id.clone(),
            canonical_component_count: self.canonical_components.len(),
            canonical_shell_required_count: self.canonical_shell_required_count,
            rendered_components,
            themed_components,
            fallback_components,
            unthemed_components,
            rendered_counts,
            themed_counts,
            fallback_counts,
            unthemed_counts,
            component_coverage_ratio,
            instance_coverage_ratio,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ResolvedTarget<'a> {
    Exact(&'a str),
    Alias(&'a str),
    Missing,
}

fn resolve_target<'a>(
    res: Option<&CompiledThemeResources>,
    primary: &'a str,
    aliases: &[&'a str],
) -> ResolvedTarget<'a> {
    let Some(res) = res else {
        return ResolvedTarget::Missing;
    };
    if res.has_component(primary) {
        return ResolvedTarget::Exact(primary);
    }
    for alias in aliases {
        if res.has_component(alias) {
            return ResolvedTarget::Alias(alias);
        }
    }
    ResolvedTarget::Missing
}

fn paint_target_or_record(
    painter: &egui::Painter,
    rect: Rect,
    res: Option<&mut CompiledThemeResources>,
    canonical_id: &str,
    aliases: &[&str],
    state: Option<&str>,
    comp_ctx: &ComponentCompositionContext,
) -> Option<[f32; 2]> {
    let target = resolve_target(res.as_deref(), canonical_id, aliases);
    let res = res?;
    match target {
        ResolvedTarget::Exact(id) => {
            match paint_compiled_component_in_context_fast(painter, rect, res, id, state, comp_ctx)
            {
                Ok(offset) => {
                    res.coverage.record_themed(canonical_id);
                    Some(offset)
                }
                Err(_) => {
                    res.coverage.record_unthemed(canonical_id);
                    None
                }
            }
        }
        ResolvedTarget::Alias(alias_id) => {
            match paint_compiled_component_in_context_fast(
                painter, rect, res, alias_id, state, comp_ctx,
            ) {
                Ok(offset) => {
                    res.coverage.record_fallback(canonical_id);
                    Some(offset)
                }
                Err(_) => {
                    res.coverage.record_unthemed(canonical_id);
                    None
                }
            }
        }
        ResolvedTarget::Missing => {
            res.coverage.record_unthemed(canonical_id);
            None
        }
    }
}

/// Record a toolkit-only fallback occurrence directly when a widget cannot use compiled IR.
pub fn record_unthemed_widget(res: Option<&mut CompiledThemeResources>, canonical_id: &str) {
    if let Some(res) = res {
        res.coverage.record_unthemed(canonical_id);
    }
}

pub fn interaction_state_key(
    resp: &Response,
    selected: bool,
    enabled: bool,
) -> Option<&'static str> {
    if !enabled {
        Some("disabled")
    } else if resp.is_pointer_button_down_on() {
        Some("pressed")
    } else if selected {
        Some("selected")
    } else if resp.has_focus() {
        Some("focused")
    } else if resp.hovered() {
        Some("hover")
    } else {
        None
    }
}

fn resolve_text_appearance(
    ui: &Ui,
    res: Option<&CompiledThemeResources>,
    role_key: &str,
    default_size: f32,
    selected: bool,
    enabled: bool,
) -> (FontId, Color32, Option<(Color32, [f32; 2])>) {
    let visuals = ui.visuals();
    let fallback_col = if !enabled {
        visuals.weak_text_color()
    } else if selected {
        visuals.strong_text_color()
    } else {
        visuals.text_color()
    };

    if let Some(res) = res
        && let Some(role) = res.resolve_typography_role(role_key)
    {
        return text_style_from_role(role, enabled, fallback_col);
    }

    (FontId::proportional(default_size), fallback_col, None)
}

fn text_style_from_role(
    role: &TypographyRoleSpec,
    enabled: bool,
    fallback_col: Color32,
) -> (FontId, Color32, Option<(Color32, [f32; 2])>) {
    let mut color = parse_hex(&role.color).unwrap_or(fallback_col);
    if !enabled {
        color = color.gamma_multiply(0.5);
    }
    let font = if role
        .font_family
        .as_deref()
        .is_some_and(|f| f.to_ascii_lowercase().contains("mono"))
    {
        FontId::monospace(role.font_size_px.clamp(8.0, 32.0))
    } else {
        FontId::proportional(role.font_size_px.clamp(8.0, 32.0))
    };
    let shadow = role
        .shadow_color
        .as_deref()
        .and_then(parse_hex)
        .map(|c| (c, role.shadow_offset_px));
    (font, color, shadow)
}

fn paint_themed_text(
    painter: &egui::Painter,
    pos: Pos2,
    align: Align2,
    text: &str,
    font: FontId,
    color: Color32,
    shadow: Option<(Color32, [f32; 2])>,
) {
    if let Some((sc, off)) = shadow {
        painter.text(pos + vec2(off[0], off[1]), align, text, font.clone(), sc);
    }
    painter.text(pos, align, text, font, color);
}

/// Paint a themed non-interactive surface container (`panel`, `toolbar`, `statusbar`, `menu_bar`, `meter`).
pub fn themed_surface_background(
    painter: &egui::Painter,
    rect: Rect,
    res: Option<&mut CompiledThemeResources>,
    canonical_id: &str,
    aliases: &[&str],
    fallback_fill: Color32,
    fallback_border: Color32,
) -> bool {
    if paint_target_or_record(
        painter,
        rect,
        res,
        canonical_id,
        aliases,
        None,
        &ComponentCompositionContext::standalone(),
    )
    .is_some()
    {
        return true;
    }
    painter.rect_filled(rect, 2.0, fallback_fill);
    painter.rect_stroke(
        rect,
        2.0,
        Stroke::new(1.0, fallback_border),
        StrokeKind::Inside,
    );
    false
}

/// Read-only normalized level meter using the active compiled theme when available.
///
/// The response has hover-only sense. `value` is normalized to `[0, 1]`; callers
/// that consume stream data are responsible for converting their source units.
pub fn themed_level_meter(
    ui: &mut Ui,
    res: Option<&mut CompiledThemeResources>,
    value: f32,
) -> Response {
    let desired = vec2(ui.available_width().clamp(120.0, 280.0), 18.0);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::hover());
    let _ = themed_surface_background(
        ui.painter(),
        rect,
        res,
        "meter",
        &["panel"],
        ui.visuals().extreme_bg_color,
        ui.visuals().widgets.inactive.bg_stroke.color,
    );
    let level = if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let fill_rect = Rect::from_min_size(
        rect.min + vec2(2.0, 2.0),
        vec2(
            (rect.width() - 4.0).max(0.0) * level,
            (rect.height() - 4.0).max(1.0),
        ),
    );
    ui.painter()
        .rect_filled(fill_rect, 1.0, ui.visuals().selection.stroke.color);
    response
}

/// Interactive compiled theme button with optional active/selected state and enabled flag.
pub fn themed_button(
    ui: &mut Ui,
    res: Option<&mut CompiledThemeResources>,
    label: &str,
    selected: bool,
    enabled: bool,
) -> Response {
    let emphasis = if selected {
        VisualEmphasis::Prominent
    } else {
        VisualEmphasis::Quiet
    };
    themed_button_inner(ui, res, label, selected, enabled, None, false, emphasis)
}

/// Interactive compiled theme button with explicit visual emphasis tier.
pub fn themed_button_with_emphasis(
    ui: &mut Ui,
    res: Option<&mut CompiledThemeResources>,
    label: &str,
    selected: bool,
    enabled: bool,
    emphasis: VisualEmphasis,
) -> Response {
    themed_button_inner(ui, res, label, selected, enabled, None, false, emphasis)
}

/// Compact compiled theme button (replaces `ui.small_button`).
pub fn themed_small_button(
    ui: &mut Ui,
    res: Option<&mut CompiledThemeResources>,
    label: &str,
) -> Response {
    themed_button_inner(
        ui,
        res,
        label,
        false,
        true,
        None,
        true,
        VisualEmphasis::Quiet,
    )
}

/// Interactive compiled theme button with explicit minimum size.
pub fn themed_button_with_min_size(
    ui: &mut Ui,
    res: Option<&mut CompiledThemeResources>,
    label: &str,
    min_size: Vec2,
    selected: bool,
    enabled: bool,
) -> Response {
    let emphasis = if selected {
        VisualEmphasis::Prominent
    } else {
        VisualEmphasis::Quiet
    };
    themed_button_inner(
        ui,
        res,
        label,
        selected,
        enabled,
        Some(min_size),
        false,
        emphasis,
    )
}

#[allow(clippy::too_many_arguments)]
fn themed_button_inner(
    ui: &mut Ui,
    res: Option<&mut CompiledThemeResources>,
    label: &str,
    selected: bool,
    enabled: bool,
    min_size_opt: Option<Vec2>,
    small: bool,
    emphasis: VisualEmphasis,
) -> Response {
    let effective_enabled = enabled && ui.is_enabled();
    let default_size = if small { 11.5 } else { 12.5 };
    let (font, text_col, shadow) = resolve_text_appearance(
        ui,
        res.as_deref(),
        if selected {
            "accent_label"
        } else {
            "button_label"
        },
        default_size,
        selected,
        effective_enabled,
    );
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), text_col);
    let pad = if small {
        vec2(10.0, 4.0)
    } else {
        vec2(16.0, 8.0)
    };
    let desired = galley.size() + pad;
    let min_dim = min_size_opt.unwrap_or(if small {
        vec2(28.0, 20.0)
    } else {
        vec2(48.0, 26.0)
    });
    let alloc_size = vec2(desired.x.max(min_dim.x), desired.y.max(min_dim.y));
    let sense = if effective_enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(alloc_size, sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, effective_enabled, label));

    let state = interaction_state_key(&response, selected, effective_enabled);
    let comp_ctx = if emphasis == VisualEmphasis::Quiet && !response.hovered() && !selected {
        ComponentCompositionContext::quiet_control()
    } else {
        ComponentCompositionContext::prominent_control()
    };
    let offset = paint_target_or_record(ui.painter(), rect, res, "button", &[], state, &comp_ctx);
    let content_offset = offset.unwrap_or_else(|| {
        let visuals = ui.visuals().widgets.style(&response);
        ui.painter().rect_filled(rect, 3.0, visuals.bg_fill);
        ui.painter()
            .rect_stroke(rect, 3.0, visuals.bg_stroke, StrokeKind::Inside);
        [0.0, 0.0]
    });

    paint_themed_text(
        ui.painter(),
        rect.center() + vec2(content_offset[0], content_offset[1]),
        Align2::CENTER_CENTER,
        label,
        font,
        text_col,
        shadow,
    );
    response
}

/// Interactive window chrome control button (`minimize`, `maximize`, `close`, `overflow`, `pin`).
pub fn themed_window_control(
    ui: &mut Ui,
    mut res: Option<&mut CompiledThemeResources>,
    glyph: &str,
    accessible_label: &str,
    size: Vec2,
) -> Response {
    let enabled = ui.is_enabled();
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    response.widget_info(|| WidgetInfo::labeled(Role::Button, enabled, accessible_label));
    let state = interaction_state_key(&response, false, enabled);
    let wc_ctx = if response.hovered() || response.is_pointer_button_down_on() {
        ComponentCompositionContext::prominent_control()
    } else {
        ComponentCompositionContext::quiet_control()
    };
    let offset = paint_target_or_record(
        ui.painter(),
        rect,
        res.as_deref_mut(),
        "window_control",
        &["button"],
        state,
        &wc_ctx,
    )
    .unwrap_or_else(|| {
        let visuals = ui.visuals().widgets.style(&response);
        ui.painter().rect_filled(rect, 2.0, visuals.bg_fill);
        [0.0, 0.0]
    });

    let (font, text_col, shadow) = resolve_text_appearance(
        ui,
        res.as_deref(),
        "window_control",
        (size.y * 0.6).clamp(10.0, 16.0),
        false,
        enabled,
    );
    let center = rect.center() + vec2(offset[0], offset[1]);
    let stroke = Stroke::new(1.5, text_col);
    let half = (size.x.min(size.y) * 0.22).clamp(3.0, 5.5);
    match glyph.trim() {
        "✕" | "×" | "x" | "X" => {
            ui.painter().line_segment(
                [center + vec2(-half, -half), center + vec2(half, half)],
                stroke,
            );
            ui.painter().line_segment(
                [center + vec2(-half, half), center + vec2(half, -half)],
                stroke,
            );
        }
        "▢" | "□" => {
            ui.painter().rect_stroke(
                Rect::from_center_size(center, vec2(half * 2.0, half * 2.0)),
                0.5,
                stroke,
                StrokeKind::Middle,
            );
        }
        "—" | "−" | "–" | "-" | "_" => {
            ui.painter().line_segment(
                [center + vec2(-half, 0.0), center + vec2(half, 0.0)],
                stroke,
            );
        }
        _ => {
            paint_themed_text(
                ui.painter(),
                center,
                Align2::CENTER_CENTER,
                glyph,
                font,
                text_col,
                shadow,
            );
        }
    }
    response
}

/// Interactive compiled theme checkbox preserving AccessKit checkbox semantics.
pub fn themed_checkbox(
    ui: &mut Ui,
    res: Option<&mut CompiledThemeResources>,
    checked: &mut bool,
    label: &str,
) -> Response {
    let mut indeterminate = false;
    themed_checkbox_with_state(ui, res, checked, &mut indeterminate, label)
}

/// Interactive compiled theme checkbox with an explicit indeterminate state.
///
/// `indeterminate` renders the dash (mixed-selection) state instead of the
/// checked state and takes visual precedence over `checked`, following
/// `egui::Checkbox::indeterminate`. Clicking an indeterminate box activates
/// it to checked and clears the indeterminate flag; clicking otherwise
/// toggles `checked`. AccessKit reports no selected state while
/// indeterminate, so a screen reader never misreports it as checked or
/// unchecked.
pub fn themed_checkbox_with_state(
    ui: &mut Ui,
    mut res: Option<&mut CompiledThemeResources>,
    checked: &mut bool,
    indeterminate: &mut bool,
    label: &str,
) -> Response {
    let enabled = ui.is_enabled();
    let active = *checked || *indeterminate;
    let (font, text_col, shadow) =
        resolve_text_appearance(ui, res.as_deref(), "label", 12.5, active, enabled);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), text_col);
    let box_size = 18.0_f32;
    let spacing = 6.0_f32;
    let total_size = vec2(
        box_size + spacing + galley.size().x + 4.0,
        box_size.max(galley.size().y + 2.0),
    );
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, mut response) = ui.allocate_exact_size(total_size, sense);
    if enabled && response.clicked() {
        if *indeterminate {
            *indeterminate = false;
            *checked = true;
        } else {
            *checked = !*checked;
        }
        response.mark_changed();
    }
    if *indeterminate {
        response.widget_info(|| WidgetInfo::labeled(Role::CheckBox, enabled, label));
    } else {
        response.widget_info(|| WidgetInfo::selected(Role::CheckBox, enabled, *checked, label));
    }

    let box_rect = Rect::from_center_size(
        pos2(rect.min.x + box_size * 0.5, rect.center().y),
        vec2(box_size, box_size),
    );
    let state = interaction_state_key(&response, active, enabled);
    let cb_ctx = if active || response.hovered() {
        ComponentCompositionContext::prominent_control()
    } else {
        ComponentCompositionContext::quiet_control()
    };
    let painted = paint_target_or_record(
        ui.painter(),
        box_rect,
        res.as_deref_mut(),
        "checkbox",
        &["button"],
        state,
        &cb_ctx,
    )
    .is_some();

    if !painted {
        let vis = ui.visuals().widgets.style(&response);
        ui.painter().rect_filled(box_rect, 2.0, vis.bg_fill);
        ui.painter()
            .rect_stroke(box_rect, 2.0, vis.bg_stroke, StrokeKind::Inside);
    }

    let mark_col = res
        .as_deref()
        .and_then(|r| r.resolve_typography_role("accent_label"))
        .and_then(|t| parse_hex(&t.color))
        .unwrap_or_else(|| ui.visuals().selection.stroke.color);
    if *indeterminate {
        ui.painter().line_segment(
            [
                pos2(box_rect.min.x + 4.0, box_rect.center().y),
                pos2(box_rect.max.x - 4.0, box_rect.center().y),
            ],
            Stroke::new(2.0, mark_col),
        );
    } else if *checked {
        let p1 = pos2(box_rect.min.x + 4.0, box_rect.center().y);
        let p2 = pos2(box_rect.center().x - 1.0, box_rect.max.y - 4.5);
        let p3 = pos2(box_rect.max.x - 3.5, box_rect.min.y + 4.0);
        ui.painter()
            .line_segment([p1, p2], Stroke::new(2.0, mark_col));
        ui.painter()
            .line_segment([p2, p3], Stroke::new(2.0, mark_col));
    }

    paint_themed_text(
        ui.painter(),
        pos2(box_rect.max.x + spacing, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        text_col,
        shadow,
    );
    response
}

/// Interactive compiled theme on/off switch preserving AccessKit `Switch`
/// semantics.
///
/// egui has no built-in switch widget, so the track and thumb are painted
/// here, following `themed_checkbox`: a 36x20 rounded track with a 16px
/// thumb that slides end to end. Click toggles `checked`.
pub fn themed_switch(
    ui: &mut Ui,
    res: Option<&mut CompiledThemeResources>,
    checked: &mut bool,
    label: &str,
) -> Response {
    let enabled = ui.is_enabled();
    let (font, text_col, shadow) =
        resolve_text_appearance(ui, res.as_deref(), "label", 12.5, *checked, enabled);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), text_col);
    let track_size = vec2(36.0, 20.0);
    let spacing = 6.0_f32;
    let total_size = vec2(
        track_size.x + spacing + galley.size().x + 4.0,
        track_size.y.max(galley.size().y + 2.0),
    );
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, mut response) = ui.allocate_exact_size(total_size, sense);
    if enabled && response.clicked() {
        *checked = !*checked;
        response.mark_changed();
    }
    response.widget_info(|| WidgetInfo::selected(Role::Switch, enabled, *checked, label));

    let track_rect = Rect::from_center_size(
        pos2(rect.min.x + track_size.x * 0.5, rect.center().y),
        track_size,
    );
    let state = interaction_state_key(&response, *checked, enabled);
    let sw_ctx = if *checked || response.hovered() {
        ComponentCompositionContext::prominent_control()
    } else {
        ComponentCompositionContext::quiet_control()
    };
    let painted = paint_target_or_record(
        ui.painter(),
        track_rect,
        res,
        "switch",
        &["button"],
        state,
        &sw_ctx,
    )
    .is_some();

    if !painted {
        let vis = ui.visuals().widgets.style(&response);
        let track_fill = if *checked {
            ui.visuals().selection.bg_fill
        } else {
            vis.bg_fill
        };
        ui.painter().rect_filled(track_rect, 10.0, track_fill);
        ui.painter()
            .rect_stroke(track_rect, 10.0, vis.bg_stroke, StrokeKind::Inside);
    }

    let thumb_r = 8.0_f32;
    let thumb_x = if *checked {
        track_rect.max.x - 2.0 - thumb_r
    } else {
        track_rect.min.x + 2.0 + thumb_r
    };
    ui.painter().circle_filled(
        pos2(thumb_x, track_rect.center().y),
        thumb_r,
        ui.visuals().text_color(),
    );

    paint_themed_text(
        ui.painter(),
        pos2(track_rect.max.x + spacing, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        text_col,
        shadow,
    );
    response
}

/// Interactive compiled theme radio button preserving AccessKit RadioButton semantics.
pub fn themed_radio(
    ui: &mut Ui,
    mut res: Option<&mut CompiledThemeResources>,
    selected: bool,
    label: &str,
) -> Response {
    let enabled = ui.is_enabled();
    let (font, text_col, shadow) =
        resolve_text_appearance(ui, res.as_deref(), "label", 12.5, selected, enabled);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), text_col);
    let box_size = 16.0_f32;
    let spacing = 6.0_f32;
    let total_size = vec2(
        box_size + spacing + galley.size().x + 4.0,
        box_size.max(galley.size().y + 2.0),
    );
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(total_size, sense);
    response.widget_info(|| WidgetInfo::selected(Role::RadioButton, enabled, selected, label));

    let dot_rect = Rect::from_center_size(
        pos2(rect.min.x + box_size * 0.5, rect.center().y),
        vec2(box_size, box_size),
    );
    let state = interaction_state_key(&response, selected, enabled);
    let rb_ctx = if selected || response.hovered() {
        ComponentCompositionContext::prominent_control()
    } else {
        ComponentCompositionContext::quiet_control()
    };
    let painted = paint_target_or_record(
        ui.painter(),
        dot_rect,
        res.as_deref_mut(),
        "radio",
        &["checkbox", "button"],
        state,
        &rb_ctx,
    )
    .is_some();

    if !painted {
        let vis = ui.visuals().widgets.style(&response);
        ui.painter().circle(
            dot_rect.center(),
            box_size * 0.44,
            vis.bg_fill,
            vis.bg_stroke,
        );
    }

    if selected {
        let dot_col = res
            .as_deref()
            .and_then(|r| r.resolve_typography_role("accent_label"))
            .and_then(|t| parse_hex(&t.color))
            .unwrap_or_else(|| ui.visuals().selection.stroke.color);
        ui.painter()
            .circle_filled(dot_rect.center(), box_size * 0.22, dot_col);
    }

    paint_themed_text(
        ui.painter(),
        pos2(dot_rect.max.x + spacing, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        font,
        text_col,
        shadow,
    );
    response
}

/// Deterministic popup `Id` used by [`themed_dropdown`] for a trigger widget `Id`.
pub fn dropdown_popup_id(button_id: Id) -> Id {
    button_id.with("popup")
}

/// Interactive compiled theme dropdown selector preserving native `egui::Popup`,
/// bounded vertical scrolling for long lists, keyboard navigation, outside-click/Escape
/// dismissal, focus restoration, and AccessKit `ComboBox`/`ListBox` semantics.
pub fn themed_dropdown<R>(
    ui: &mut Ui,
    res: Option<&mut CompiledThemeResources>,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    selected_text: &str,
    min_width: f32,
    mut add_contents: impl FnMut(&mut Ui, Option<&mut CompiledThemeResources>) -> R,
) -> Response {
    let mut res = res;
    let enabled = ui.is_enabled();
    let id = ui.make_persistent_id(id_salt);
    let popup_id = dropdown_popup_id(id);
    let was_open = egui::Popup::is_id_open(ui.ctx(), popup_id);

    let (font, text_col, shadow) =
        resolve_text_appearance(ui, res.as_deref(), "label", 12.0, was_open, enabled);
    let galley = ui
        .painter()
        .layout_no_wrap(selected_text.to_owned(), font.clone(), text_col);
    let desired_w = (galley.size().x + 30.0).max(min_width);
    let (rect, _) = ui.allocate_exact_size(vec2(desired_w, 24.0), Sense::hover());
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(rect, id, sense);
    response.widget_info(|| {
        let mut info = WidgetInfo::new(Role::ComboBox);
        info.enabled = enabled;
        info.current_text_value = Some(selected_text.to_owned());
        info
    });

    if enabled
        && !was_open
        && response.has_focus()
        && ui.input(|i| i.key_pressed(Key::ArrowDown) || i.key_pressed(Key::ArrowUp))
    {
        egui::Popup::open_id(ui.ctx(), popup_id);
        ui.ctx().request_repaint();
    }

    let is_open = enabled && egui::Popup::is_id_open(ui.ctx(), popup_id);
    let escape_pressed = was_open && ui.input(|i| i.key_pressed(Key::Escape));

    let state = interaction_state_key(&response, is_open, enabled);
    let dd_ctx = if is_open || response.hovered() {
        ComponentCompositionContext::prominent_control()
    } else {
        ComponentCompositionContext::quiet_control()
    };
    let offset = paint_target_or_record(
        ui.painter(),
        rect,
        res.as_deref_mut(),
        "dropdown",
        &["button"],
        state,
        &dd_ctx,
    )
    .unwrap_or_else(|| {
        let vis = ui.visuals().widgets.style(&response);
        ui.painter().rect_filled(rect, 3.0, vis.bg_fill);
        ui.painter()
            .rect_stroke(rect, 3.0, vis.bg_stroke, StrokeKind::Inside);
        [0.0, 0.0]
    });

    paint_themed_text(
        ui.painter(),
        pos2(rect.min.x + 8.0 + offset[0], rect.center().y + offset[1]),
        Align2::LEFT_CENTER,
        selected_text,
        font,
        text_col,
        shadow,
    );
    let arrow_center = pos2(rect.max.x - 10.0 + offset[0], rect.center().y + offset[1]);
    let aw = 3.8_f32;
    let ah = 2.6_f32;
    let pts = if is_open {
        vec![
            arrow_center + vec2(-aw, ah),
            arrow_center + vec2(aw, ah),
            arrow_center + vec2(0.0, -ah),
        ]
    } else {
        vec![
            arrow_center + vec2(-aw, -ah),
            arrow_center + vec2(aw, -ah),
            arrow_center + vec2(0.0, ah),
        ]
    };
    ui.painter()
        .add(egui::Shape::convex_polygon(pts, text_col, Stroke::NONE));

    let max_popup_h = (ui.ctx().content_rect().height() * 0.55).clamp(180.0, 380.0);
    let popup_frame = egui::Frame::popup(ui.style())
        .fill(ui.visuals().window_fill())
        .stroke(ui.visuals().window_stroke())
        .inner_margin(4.0);

    let popup_inner = if enabled {
        egui::Popup::menu(&response)
            .id(popup_id)
            .width(rect.width().max(min_width))
            .gap(2.0)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
            .frame(popup_frame)
            .show(|ui| {
                ui.set_min_width(ui.available_width());
                egui::ScrollArea::vertical()
                    .id_salt(popup_id.with("scroll"))
                    .max_height(max_popup_h)
                    .show(ui, |ui| {
                        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
                        add_contents(ui, res)
                    })
                    .inner
            })
    } else {
        if was_open {
            egui::Popup::close_id(ui.ctx(), popup_id);
        }
        None
    };

    if popup_inner.is_some() {
        ui.ctx().accesskit_node_builder(popup_id, |node| {
            node.set_role(accesskit::Role::ListBox);
        });
    }
    if escape_pressed && !egui::Popup::is_id_open(ui.ctx(), popup_id) {
        response.request_focus();
    }

    response
}

/// Interactive compiled theme single-line text input field.
pub fn themed_text_input(
    ui: &mut Ui,
    res: Option<&mut CompiledThemeResources>,
    text: &mut String,
    hint: &str,
    desired_width: f32,
) -> Response {
    themed_text_input_with_options(ui, res, text, hint, desired_width, false, false)
}

/// Interactive compiled theme text input field.
///
/// `multiline` renders a multi-line editor (three lines tall) instead of a
/// single line; `password` masks the entered value. Both default to `false`
/// in [`themed_text_input`], so existing single-line callers are unchanged.
/// The persistent edit id is unchanged from `themed_text_input`, so existing
/// fields keep their focus state.
pub fn themed_text_input_with_options(
    ui: &mut Ui,
    res: Option<&mut CompiledThemeResources>,
    text: &mut String,
    hint: &str,
    desired_width: f32,
    multiline: bool,
    password: bool,
) -> Response {
    themed_text_input_with_rows(ui, res, text, hint, desired_width, multiline, password, 3)
}

/// As [`themed_text_input_with_options`] with configurable multiline rows.
#[allow(clippy::too_many_arguments)]
pub fn themed_text_input_with_rows(
    ui: &mut Ui,
    res: Option<&mut CompiledThemeResources>,
    text: &mut String,
    hint: &str,
    desired_width: f32,
    multiline: bool,
    password: bool,
    rows: usize,
) -> Response {
    let rect_width = desired_width.max(64.0);
    let rows = rows.clamp(1, 40);
    let height = if multiline { 24.0 * rows as f32 } else { 24.0 };
    let avail = ui.available_rect_before_wrap();
    let expected_rect = Rect::from_min_size(avail.min, vec2(rect_width, height));
    let edit_id = ui.make_persistent_id(("themed_text_input", hint, rect_width.to_bits()));
    let enabled = ui.is_enabled();
    let has_focus = enabled && ui.memory(|m| m.has_focus(edit_id));
    let state = if !enabled {
        Some("disabled")
    } else if has_focus {
        Some("focused")
    } else {
        None
    };

    let (_, input_col, _) =
        resolve_text_appearance(ui, res.as_deref(), "input", 12.5, has_focus, enabled);
    let ti_ctx = if has_focus {
        ComponentCompositionContext::prominent_control()
    } else {
        ComponentCompositionContext::quiet_control()
    };
    let bg_painted = paint_target_or_record(
        ui.painter(),
        expected_rect,
        res,
        "text_input",
        &["panel"],
        state,
        &ti_ctx,
    )
    .is_some();

    ui.scope(|ui| {
        if bg_painted {
            ui.visuals_mut().extreme_bg_color = Color32::TRANSPARENT;
            ui.visuals_mut().override_text_color = Some(input_col);
            ui.visuals_mut().widgets.inactive.bg_stroke = Stroke::NONE;
            ui.visuals_mut().widgets.hovered.bg_stroke = Stroke::NONE;
            ui.visuals_mut().widgets.active.bg_stroke = Stroke::NONE;
        }
        let mut edit = if multiline {
            egui::TextEdit::multiline(text).desired_rows(rows)
        } else {
            egui::TextEdit::singleline(text)
        }
        .id(edit_id)
        .hint_text(hint)
        .password(password)
        .desired_width(rect_width - 12.0);
        if bg_painted {
            edit = edit.frame(egui::Frame::NONE);
        }
        ui.add_sized(vec2(rect_width, height), edit)
    })
    .inner
}

/// Paint a compiled theme splitter divider inside an already allocated splitter rect.
pub fn themed_splitter(
    painter: &egui::Painter,
    rect: Rect,
    res: Option<&mut CompiledThemeResources>,
    hovered: bool,
    dragging: bool,
    fallback_color: Color32,
) {
    let state = if dragging {
        Some("pressed")
    } else if hovered {
        Some("hover")
    } else {
        None
    };
    if paint_target_or_record(
        painter,
        rect,
        res,
        "splitter",
        &["button"],
        state,
        &ComponentCompositionContext::quiet_control(),
    )
    .is_none()
    {
        painter.rect_filled(rect, 0.0, fallback_color);
    }
}

/// Paint a themed toolbar or statusbar background band over a rect.
pub fn themed_toolbar(
    painter: &egui::Painter,
    rect: Rect,
    res: Option<&mut CompiledThemeResources>,
    fallback_fill: Color32,
    fallback_border: Color32,
) -> bool {
    themed_surface_background(
        painter,
        rect,
        res,
        "toolbar",
        &["titlebar", "panel"],
        fallback_fill,
        fallback_border,
    )
}

/// Paint a themed statusbar background band over a rect.
pub fn themed_statusbar(
    painter: &egui::Painter,
    rect: Rect,
    res: Option<&mut CompiledThemeResources>,
    fallback_fill: Color32,
    fallback_border: Color32,
) -> bool {
    themed_surface_background(
        painter,
        rect,
        res,
        "statusbar",
        &["panel"],
        fallback_fill,
        fallback_border,
    )
}

/// Interactive compiled theme linear slider (`0.0..=1.0`).
pub fn themed_slider(
    ui: &mut Ui,
    res: Option<&mut CompiledThemeResources>,
    id: Id,
    value: &mut f32,
    accessible_label: &str,
    size: Vec2,
) -> Response {
    let enabled = ui.is_enabled();
    let sense = if enabled {
        Sense::click_and_drag()
    } else {
        Sense::hover()
    };
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let mut response = ui.interact(rect, id, sense);
    if enabled
        && (response.dragged() || response.clicked())
        && let Some(pos) = response.interact_pointer_pos()
    {
        let t = if rect.width() >= rect.height() {
            ((pos.x - rect.min.x) / rect.width().max(1.0)).clamp(0.0, 1.0)
        } else {
            (1.0 - (pos.y - rect.min.y) / rect.height().max(1.0)).clamp(0.0, 1.0)
        };
        *value = t;
        response.mark_changed();
    }
    if enabled && response.has_focus() {
        let mut step = 0.0_f32;
        if ui.input(|i| i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::ArrowUp)) {
            step += 0.05;
        }
        if ui.input(|i| i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::ArrowDown)) {
            step -= 0.05;
        }
        if ui.input(|i| i.key_pressed(Key::Home)) {
            *value = 0.0;
            response.mark_changed();
        } else if ui.input(|i| i.key_pressed(Key::End)) {
            *value = 1.0;
            response.mark_changed();
        } else if step != 0.0 {
            *value = (*value + step).clamp(0.0, 1.0);
            response.mark_changed();
        }
    }
    response.widget_info(|| WidgetInfo::slider(enabled, f64::from(*value), accessible_label));

    let state = interaction_state_key(&response, false, enabled);
    if paint_target_or_record(
        ui.painter(),
        rect,
        res,
        "slider",
        &["panel"],
        state,
        &ComponentCompositionContext::quiet_control(),
    )
    .is_none()
    {
        ui.painter()
            .rect_filled(rect, 3.0, ui.visuals().extreme_bg_color);
    }

    let t = value.clamp(0.0, 1.0);
    let thumb_rect = if rect.width() >= rect.height() {
        let tx = rect.min.x + 6.0 + (rect.width() - 12.0).max(1.0) * t;
        Rect::from_center_size(
            pos2(tx, rect.center().y),
            vec2(12.0, rect.height().min(20.0)),
        )
    } else {
        let ty = rect.max.y - 6.0 - (rect.height() - 12.0).max(1.0) * t;
        Rect::from_center_size(
            pos2(rect.center().x, ty),
            vec2(rect.width().min(20.0), 12.0),
        )
    };
    ui.painter()
        .rect_filled(thumb_rect, 2.0, ui.visuals().selection.stroke.color);
    response
}

/// Interactive compiled theme two-thumb range slider (`0.0..=1.0` per thumb).
///
/// Follows `themed_slider`: pointer drag/click moves the nearer thumb, the
/// thumbs never cross, and the track maps by rect aspect so vertical sizes
/// render vertically. The fill between the thumbs is painted in the
/// selection colour. Keyboard adjustment is not implemented yet (see the
/// batch PR); pointer interaction is the supported path.
pub fn themed_range_slider(
    ui: &mut Ui,
    res: Option<&mut CompiledThemeResources>,
    id: Id,
    low: &mut f32,
    high: &mut f32,
    accessible_label: &str,
    size: Vec2,
) -> Response {
    let enabled = ui.is_enabled();
    let sense = if enabled {
        Sense::click_and_drag()
    } else {
        Sense::hover()
    };
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let mut response = ui.interact(rect, id, sense);
    if enabled
        && (response.dragged() || response.clicked())
        && let Some(pos) = response.interact_pointer_pos()
    {
        let t = if rect.width() >= rect.height() {
            ((pos.x - rect.min.x) / rect.width().max(1.0)).clamp(0.0, 1.0)
        } else {
            (1.0 - (pos.y - rect.min.y) / rect.height().max(1.0)).clamp(0.0, 1.0)
        };
        if (t - *low).abs() <= (t - *high).abs() {
            *low = t.min(*high);
        } else {
            *high = t.max(*low);
        }
        response.mark_changed();
    }
    // AccessKit exposes a single slider value; report the low thumb and
    // keep the full range in the bound data model (see render_range_slider).
    response.widget_info(|| WidgetInfo::slider(enabled, f64::from(*low), accessible_label));

    let state = interaction_state_key(&response, false, enabled);
    if paint_target_or_record(
        ui.painter(),
        rect,
        res,
        "range_slider",
        &["panel"],
        state,
        &ComponentCompositionContext::quiet_control(),
    )
    .is_none()
    {
        ui.painter()
            .rect_filled(rect, 3.0, ui.visuals().extreme_bg_color);
    }

    let lo = low.clamp(0.0, 1.0);
    let hi = high.clamp(0.0, 1.0);
    let thumb_col = ui.visuals().selection.stroke.color;
    if rect.width() >= rect.height() {
        let lx = rect.min.x + 6.0 + (rect.width() - 12.0).max(1.0) * lo;
        let hx = rect.min.x + 6.0 + (rect.width() - 12.0).max(1.0) * hi;
        ui.painter().rect_filled(
            Rect::from_min_max(
                pos2(lx, rect.center().y - 3.0),
                pos2(hx, rect.center().y + 3.0),
            ),
            3.0,
            ui.visuals().selection.bg_fill,
        );
        for tx in [lx, hx] {
            ui.painter().rect_filled(
                Rect::from_center_size(
                    pos2(tx, rect.center().y),
                    vec2(12.0, rect.height().min(20.0)),
                ),
                2.0,
                thumb_col,
            );
        }
    } else {
        let ly = rect.max.y - 6.0 - (rect.height() - 12.0).max(1.0) * lo;
        let hy = rect.max.y - 6.0 - (rect.height() - 12.0).max(1.0) * hi;
        ui.painter().rect_filled(
            Rect::from_min_max(
                pos2(rect.center().x - 3.0, hy),
                pos2(rect.center().x + 3.0, ly),
            ),
            3.0,
            ui.visuals().selection.bg_fill,
        );
        for ty in [ly, hy] {
            ui.painter().rect_filled(
                Rect::from_center_size(
                    pos2(rect.center().x, ty),
                    vec2(rect.width().min(20.0), 12.0),
                ),
                2.0,
                thumb_col,
            );
        }
    }
    response
}

/// Interactive compiled theme rotary control dial (`0.0..=1.0`, vertical drag + keyboard).
pub fn themed_rotary_dial(
    ui: &mut Ui,
    mut res: Option<&mut CompiledThemeResources>,
    id: Id,
    value: &mut f32,
    accessible_label: &str,
    diameter: f32,
) -> Response {
    let enabled = ui.is_enabled();
    let size = vec2(diameter.max(24.0), diameter.max(24.0));
    let sense = if enabled {
        Sense::click_and_drag()
    } else {
        Sense::hover()
    };
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let mut response = ui.interact(rect, id, sense);
    if enabled && response.dragged() {
        let dy = ui.input(|i| i.pointer.delta().y);
        *value = (*value - dy / 140.0).clamp(0.0, 1.0);
        response.mark_changed();
    }
    if enabled && response.has_focus() {
        let mut step = 0.0_f32;
        if ui.input(|i| i.key_pressed(Key::ArrowRight) || i.key_pressed(Key::ArrowUp)) {
            step += 0.05;
        }
        if ui.input(|i| i.key_pressed(Key::ArrowLeft) || i.key_pressed(Key::ArrowDown)) {
            step -= 0.05;
        }
        if step != 0.0 {
            *value = (*value + step).clamp(0.0, 1.0);
            response.mark_changed();
        }
    }
    response.widget_info(|| WidgetInfo::slider(enabled, f64::from(*value), accessible_label));

    let state = interaction_state_key(&response, false, enabled);
    if paint_target_or_record(
        ui.painter(),
        rect,
        res.as_deref_mut(),
        "rotary_dial",
        &["slider"],
        state,
        &ComponentCompositionContext::quiet_control(),
    )
    .is_none()
    {
        ui.painter().circle(
            rect.center(),
            rect.width() * 0.45,
            ui.visuals().widgets.inactive.bg_fill,
            ui.visuals().widgets.inactive.bg_stroke,
        );
    }

    let angle =
        (-135.0_f32 + 270.0 * value.clamp(0.0, 1.0)).to_radians() - std::f32::consts::FRAC_PI_2;
    let r = rect.width().min(rect.height()) * 0.36;
    let c = rect.center();
    let tip = pos2(c.x + angle.cos() * r, c.y + angle.sin() * r);
    let indicator_col = res
        .as_deref()
        .and_then(|r| r.resolve_typography_role("accent_label"))
        .and_then(|t| parse_hex(&t.color))
        .unwrap_or_else(|| ui.visuals().selection.stroke.color);
    ui.painter()
        .line_segment([c, tip], Stroke::new(2.0, indicator_col));
    response
}

fn parse_hex(s: &str) -> Option<Color32> {
    let hex = s.trim().strip_prefix('#')?;
    match hex.len() {
        6 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            Some(Color32::from_rgb(r, g, b))
        }
        8 => {
            let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
            let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
            let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
            let a = u8::from_str_radix(&hex[6..8], 16).ok()?;
            Some(Color32::from_rgba_unmultiplied(r, g, b, a))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiled_theme::CompiledThemeResources;
    use doofusdock_core::{
        CompiledComponentSpec, GraphicalLayer, MaterialKind, MaterialSpec, RenderingMethod,
        THEME_IR_SCHEMA_VERSION, ThemeCompilationMode, ThemeIr,
    };

    #[test]
    fn coverage_tracker_distinguishes_themed_fallback_and_unthemed() {
        let mut tracker = ThemeCoverageTracker::new(Some("demo-theme".into()));
        tracker.record_themed("button");
        tracker.record_themed("button");
        tracker.record_fallback("dropdown");
        tracker.record_unthemed("checkbox");
        let rep = tracker.snapshot();
        assert_eq!(rep.active_theme_id.as_deref(), Some("demo-theme"));
        assert!(rep.canonical_component_count >= 15);
        assert_eq!(rep.themed_components, vec!["button".to_string()]);
        assert_eq!(rep.fallback_components, vec!["dropdown".to_string()]);
        assert_eq!(rep.unthemed_components, vec!["checkbox".to_string()]);
        assert!((rep.instance_coverage_ratio - 0.5).abs() < 1e-6);
    }

    #[test]
    fn themed_level_meter_keeps_fallback_geometry_and_hover_only_semantics() {
        let ctx = egui::Context::default();
        let screen = Rect::from_min_size(Pos2::ZERO, vec2(400.0, 100.0));
        let mut accent = Color32::TRANSPARENT;
        let mut response = None;
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            &mut |ui: &mut Ui| {
                accent = ui.visuals().selection.stroke.color;
                response = Some(themed_level_meter(ui, None, 0.5));
            },
        );

        let response = response.unwrap();
        assert_eq!(response.sense, Sense::hover());
        assert_eq!(response.rect.width(), 280.0);
        assert_eq!(response.rect.height(), 18.0);
        let fill = out
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape)
                    if shape.fill == accent && (shape.rect.height() - 14.0).abs() < 0.01 =>
                {
                    Some(shape.rect)
                }
                _ => None,
            })
            .expect("normalized meter fill should be painted");
        assert!((fill.width() - 138.0).abs() < 0.01);
        assert!((fill.left() - (response.rect.left() + 2.0)).abs() < 0.01);
        assert!((fill.top() - (response.rect.top() + 2.0)).abs() < 0.01);
        out.textures_delta.clear();
    }

    #[test]
    fn themed_level_meter_maps_non_finite_values_to_empty_fill() {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 100.0))),
                ..Default::default()
            },
            &mut |ui: &mut Ui| {
                let _ = themed_level_meter(ui, None, f32::NAN);
            },
        );
        let mut fills = out
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape) if (shape.rect.height() - 14.0).abs() < 0.01 => {
                    Some(shape.rect.width())
                }
                _ => None,
            });
        assert!(fills.any(|width| width <= 0.01));
        out.textures_delta.clear();
    }

    #[test]
    fn themed_widgets_preserve_interaction_and_record_coverage() {
        let mut materials = BTreeMap::new();
        materials.insert(
            "mat.face".into(),
            MaterialSpec {
                id: "mat.face".into(),
                material: MaterialKind::Flat {
                    color: "#224466".into(),
                },
                ..Default::default()
            },
        );
        let mut components = BTreeMap::new();
        for (id, ucm_id) in [("button", "ui.button"), ("dropdown", "ui.dropdown")] {
            components.insert(
                id.into(),
                CompiledComponentSpec {
                    component_id: id.into(),
                    ucm_id: ucm_id.into(),
                    role: id.into(),
                    min_size_px: [24.0, 20.0],
                    padding_px: [2.0; 4],
                    layers: vec![GraphicalLayer {
                        id: format!("{id}-bg"),
                        method: RenderingMethod::CssStyle,
                        material_id: Some("mat.face".into()),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
            );
        }
        let ir = ThemeIr {
            schema_version: THEME_IR_SCHEMA_VERSION,
            theme_id: "widget-test".into(),
            name: "Widget Test".into(),
            mode: ThemeCompilationMode::FidelityFirst,
            source_sha256: "0".repeat(64),
            reference_dimensions: [64, 64],
            materials,
            components,
            ..Default::default()
        };
        let mut res = CompiledThemeResources::from_in_memory(ir, BTreeMap::new(), BTreeMap::new());
        let ctx = egui::Context::default();
        let mut checked = false;
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(260.0, 120.0))),
                ..Default::default()
            },
            &mut |ui: &mut egui::Ui| {
                let _ = themed_button(ui, Some(&mut res), "Apply", false, true);
                let _ = themed_checkbox(ui, Some(&mut res), &mut checked, "Sync");
            },
        );
        out.textures_delta.clear();
        let cov = res.finalize_coverage_report();
        assert!(cov.themed_components.contains(&"button".to_string()));
        assert!(cov.fallback_components.contains(&"checkbox".to_string()));
        assert!(cov.unthemed_components.is_empty());
    }

    /// Run themed widgets headlessly once and return the painted shapes.
    fn run_themed_once(mut render: impl FnMut(&mut egui::Ui)) -> Vec<egui::Shape> {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(260.0, 120.0))),
                ..Default::default()
            },
            &mut |ui: &mut egui::Ui| render(ui),
        );
        let shapes: Vec<egui::Shape> = out
            .shapes
            .into_iter()
            .map(|clipped| clipped.shape)
            .collect();
        out.textures_delta.clear();
        shapes
    }

    #[test]
    fn themed_switch_thumb_slides_end_to_end() {
        let off = run_themed_once(|ui| {
            let mut checked = false;
            let _ = themed_switch(ui, None, &mut checked, "Power");
        });
        let on = run_themed_once(|ui| {
            let mut checked = true;
            let _ = themed_switch(ui, None, &mut checked, "Power");
        });
        let thumb_x = |shapes: &[egui::Shape]| {
            shapes
                .iter()
                .find_map(|shape| match shape {
                    egui::Shape::Circle(circle) => Some(circle.center.x),
                    _ => None,
                })
                .expect("switch paints a thumb circle")
        };
        assert!(
            thumb_x(&off) < thumb_x(&on),
            "off thumb ({}) must sit left of on thumb ({})",
            thumb_x(&off),
            thumb_x(&on)
        );
        for shapes in [&off, &on] {
            assert!(
                shapes.iter().any(|shape| matches!(
                    shape,
                    egui::Shape::Rect(rect)
                        if (rect.rect.width() - 36.0).abs() < 1.0
                            && (rect.rect.height() - 20.0).abs() < 1.0
                )),
                "switch paints a 36x20 track, got {shapes:?}"
            );
        }
    }

    #[test]
    fn themed_checkbox_indeterminate_paints_dash_not_check() {
        let dash = run_themed_once(|ui| {
            let mut checked = false;
            let mut indeterminate = true;
            let _ = themed_checkbox_with_state(ui, None, &mut checked, &mut indeterminate, "All");
        });
        let segments: Vec<_> = dash
            .iter()
            .filter_map(|shape| match shape {
                egui::Shape::LineSegment { points, .. } => Some(points),
                _ => None,
            })
            .collect();
        assert_eq!(
            segments.len(),
            1,
            "indeterminate paints exactly one dash segment, got {segments:?}"
        );
        let points = segments[0];
        assert!(
            (points[0].y - points[1].y).abs() < 0.01,
            "indeterminate dash is horizontal, got {points:?}"
        );
        assert!(
            (points[1].x - points[0].x).abs() > 8.0,
            "indeterminate dash spans the box, got {points:?}"
        );

        let check = run_themed_once(|ui| {
            let mut checked = true;
            let _ = themed_checkbox(ui, None, &mut checked, "All");
        });
        let check_segments = check
            .iter()
            .filter(|shape| matches!(shape, egui::Shape::LineSegment { .. }))
            .count();
        assert_eq!(
            check_segments, 2,
            "checked paints the two-segment check mark, got {check_segments}"
        );
    }

    #[test]
    fn themed_range_slider_paints_two_thumbs_with_fill_between() {
        let shapes = run_themed_once(|ui| {
            let mut low = 0.25_f32;
            let mut high = 0.75_f32;
            let _ = themed_range_slider(
                ui,
                None,
                Id::unique("range"),
                &mut low,
                &mut high,
                "Gain",
                vec2(150.0, 22.0),
            );
        });
        let rects: Vec<Rect> = shapes
            .iter()
            .filter_map(|shape| match shape {
                egui::Shape::Rect(rect) => Some(rect.rect),
                _ => None,
            })
            .collect();
        let track = rects
            .iter()
            .find(|rect| (rect.width() - 150.0).abs() < 1.0 && (rect.height() - 22.0).abs() < 1.0)
            .expect("range slider paints a 150x22 track");
        let mut thumbs: Vec<Rect> = rects
            .iter()
            .copied()
            .filter(|rect| (rect.width() - 12.0).abs() < 1.0 && (rect.height() - 20.0).abs() < 1.0)
            .collect();
        thumbs.sort_by(|a, b| a.center().x.partial_cmp(&b.center().x).unwrap());
        assert_eq!(
            thumbs.len(),
            2,
            "range slider paints two thumbs, got {rects:?}"
        );
        let expected_low = track.min.x + 6.0 + (track.width() - 12.0) * 0.25;
        let expected_high = track.min.x + 6.0 + (track.width() - 12.0) * 0.75;
        assert!(
            (thumbs[0].center().x - expected_low).abs() < 1.0,
            "low thumb sits at 25% of the track, got {}",
            thumbs[0].center().x
        );
        assert!(
            (thumbs[1].center().x - expected_high).abs() < 1.0,
            "high thumb sits at 75% of the track, got {}",
            thumbs[1].center().x
        );
        assert!(
            rects
                .iter()
                .any(|rect| (rect.height() - 6.0).abs() < 1.0 && (rect.width() - 69.0).abs() < 1.0),
            "range slider paints a fill between the thumbs, got {rects:?}"
        );
    }

    #[test]
    fn dropdown_pointer_press_release_selects_option_closes_and_scrolls_long_lists() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let options: Vec<String> = (0..30).map(|i| format!("theme_option_{i:02}")).collect();
        let mut selected = options[0].clone();

        let mut trigger_rect = Rect::NOTHING;
        let mut third_option_rect = Rect::NOTHING;
        let run_step = |events: Vec<egui::Event>,
                        selected: &mut String,
                        trigger_rect: &mut Rect,
                        third_option_rect: &mut Rect|
         -> bool {
            let mut popup_open = false;
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(480.0, 320.0))),
                    focused: true,
                    events,
                    ..Default::default()
                },
                &mut |ui: &mut egui::Ui| {
                    let current_selected = selected.clone();
                    let resp = themed_dropdown(
                        ui,
                        None,
                        "gate_a_combo",
                        &current_selected,
                        160.0,
                        |ui, _| {
                            for (idx, opt) in options.iter().enumerate() {
                                let r = ui.selectable_value(selected, opt.clone(), opt);
                                if idx == 2 {
                                    *third_option_rect = r.rect;
                                }
                            }
                        },
                    );
                    *trigger_rect = resp.rect;
                    let popup_id = dropdown_popup_id(resp.id);
                    popup_open = egui::Popup::is_id_open(ui.ctx(), popup_id);
                },
            );
            out.textures_delta.clear();
            popup_open
        };

        // Frame 1: measure trigger
        let open1 = run_step(
            vec![],
            &mut selected,
            &mut trigger_rect,
            &mut third_option_rect,
        );
        assert!(!open1);

        // Frame 2-3: press & release trigger to open popup
        let trig_center = trigger_rect.center();
        run_step(
            vec![
                egui::Event::PointerMoved(trig_center),
                egui::Event::PointerButton {
                    pos: trig_center,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            &mut selected,
            &mut trigger_rect,
            &mut third_option_rect,
        );
        let open3 = run_step(
            vec![egui::Event::PointerButton {
                pos: trig_center,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            &mut selected,
            &mut trigger_rect,
            &mut third_option_rect,
        );
        assert!(open3, "clicking dropdown trigger must open popup");
        // Settle one repaint frame after Popup's initial sizing_pass
        let open_settled = run_step(
            vec![],
            &mut selected,
            &mut trigger_rect,
            &mut third_option_rect,
        );
        assert!(open_settled);
        assert!(third_option_rect.height() > 0.0);

        // Frame 4-5: hover & press child selectable_value -> MUST stay open through pointer press,
        // then commit on release and auto-close!
        let opt_center = third_option_rect.center();
        let open_on_press = run_step(
            vec![
                egui::Event::PointerMoved(opt_center),
                egui::Event::PointerButton {
                    pos: opt_center,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            &mut selected,
            &mut trigger_rect,
            &mut third_option_rect,
        );
        assert!(
            open_on_press,
            "popup must NOT close on pointer press before release triggers selectable_value click"
        );
        let open_after_release = run_step(
            vec![egui::Event::PointerButton {
                pos: opt_center,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }],
            &mut selected,
            &mut trigger_rect,
            &mut third_option_rect,
        );
        assert_eq!(selected, "theme_option_02");
        assert!(
            !open_after_release,
            "popup must close automatically after option selection"
        );
    }

    #[test]
    fn dropdown_escape_outside_click_and_multiple_dropdowns_behave_cleanly() {
        let ctx = egui::Context::default();
        let mut sel_a = "A1".to_owned();
        let mut sel_b = "B1".to_owned();

        let mut frame = |events: Vec<egui::Event>| {
            let mut open_a = false;
            let mut open_b = false;
            let mut rect_a = Rect::NOTHING;
            let mut id_a = Id::NULL;
            let cur_a = sel_a.clone();
            let cur_b = sel_b.clone();
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(480.0, 320.0))),
                    focused: true,
                    events,
                    ..Default::default()
                },
                &mut |ui: &mut egui::Ui| {
                    let ra = themed_dropdown(ui, None, "dd_a", &cur_a, 100.0, |ui, _| {
                        ui.selectable_value(&mut sel_a, "A1".into(), "A1");
                        ui.selectable_value(&mut sel_a, "A2".into(), "A2");
                    });
                    let rb = themed_dropdown(ui, None, "dd_b", &cur_b, 100.0, |ui, _| {
                        ui.selectable_value(&mut sel_b, "B1".into(), "B1");
                        ui.selectable_value(&mut sel_b, "B2".into(), "B2");
                    });
                    rect_a = ra.rect;
                    id_a = ra.id;
                    open_a = egui::Popup::is_id_open(ui.ctx(), dropdown_popup_id(id_a));
                    open_b = egui::Popup::is_id_open(ui.ctx(), dropdown_popup_id(rb.id));
                },
            );
            out.textures_delta.clear();
            (open_a, open_b, rect_a, id_a)
        };

        let (_, _, trigger_a, id_a) = frame(vec![]);
        let ca = trigger_a.center();
        frame(vec![
            egui::Event::PointerMoved(ca),
            egui::Event::PointerButton {
                pos: ca,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ]);
        let (oa, ob, _, _) = frame(vec![egui::Event::PointerButton {
            pos: ca,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }]);
        assert!(oa && !ob);

        // Escape closes popup A and restores focus to trigger A
        let (oa2, _, _, _) = frame(vec![egui::Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }]);
        assert!(!oa2);
        assert!(ctx.memory(|m| m.has_focus(id_a)));

        // ArrowDown while focused reopens dropdown A
        let (oa3, _, _, _) = frame(vec![egui::Event::Key {
            key: Key::ArrowDown,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        }]);
        assert!(oa3);

        // Outside click closes dropdown A
        let outside = pos2(440.0, 280.0);
        frame(vec![
            egui::Event::PointerMoved(outside),
            egui::Event::PointerButton {
                pos: outside,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
        ]);
        let (oa4, _, _, _) = frame(vec![egui::Event::PointerButton {
            pos: outside,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        }]);
        assert!(!oa4);
    }

    #[test]
    fn universal_widgets_audit_keyboard_disabled_and_radio() {
        let ctx = egui::Context::default();
        let mut checked = false;
        let mut radio_val = 0usize;
        let mut slider_val = 0.5_f32;
        let mut dial_val = 0.5_f32;
        let mut text = String::from("ok");
        let slider_id = Id::unique("audit_slider");
        let dial_id = Id::unique("audit_dial");

        ctx.memory_mut(|m| m.request_focus(slider_id));
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))),
                focused: true,
                events: vec![egui::Event::Key {
                    key: Key::ArrowRight,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            },
            &mut |ui: &mut egui::Ui| {
                let r_slider = themed_slider(
                    ui,
                    None,
                    slider_id,
                    &mut slider_val,
                    "Gain",
                    vec2(120.0, 20.0),
                );
                assert!(r_slider.changed());
                let _ = themed_rotary_dial(ui, None, dial_id, &mut dial_val, "Dial", 32.0);
                let _ = themed_text_input(ui, None, &mut text, "Search", 120.0);
                let _ = themed_radio(ui, None, radio_val == 0, "Opt A");
                ui.add_enabled_ui(false, |ui| {
                    let dis_btn = themed_button(ui, None, "Disabled", false, true);
                    assert!(!dis_btn.sense.senses_click());
                    let mut was = false;
                    let dis_cb = themed_checkbox(ui, None, &mut was, "Locked");
                    assert!(!dis_cb.sense.senses_click());
                    let dis_radio = themed_radio(ui, None, false, "Off");
                    assert!(!dis_radio.sense.senses_click());
                    let _ = themed_dropdown(ui, None, "dis_dd", "X", 80.0, |_, _| {});
                    let _ = &mut checked;
                    let _ = &mut radio_val;
                });
            },
        );
        out.textures_delta.clear();
        assert!((slider_val - 0.55).abs() < 1e-5);
    }

    #[test]
    fn themed_text_input_multiline_is_taller_and_password_masks_value() {
        let ctx = egui::Context::default();
        let mut single = String::from("alpha");
        let mut multi = String::from("one\ntwo");
        let mut secret = String::from("hunter2");
        let mut single_rect = Rect::NOTHING;
        let mut multi_rect = Rect::NOTHING;
        let mut secret_rect = Rect::NOTHING;
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 300.0))),
                ..Default::default()
            },
            &mut |ui: &mut egui::Ui| {
                single_rect = themed_text_input(ui, None, &mut single, "Single", 200.0).rect;
                multi_rect = themed_text_input_with_options(
                    ui, None, &mut multi, "Multi", 200.0, true, false,
                )
                .rect;
                secret_rect = themed_text_input_with_options(
                    ui,
                    None,
                    &mut secret,
                    "Secret",
                    200.0,
                    false,
                    true,
                )
                .rect;
            },
        );
        assert!(
            (single_rect.height() - 24.0).abs() < 0.01,
            "single-line field should stay 24px tall, got {:?}",
            single_rect
        );
        assert!(
            (multi_rect.height() - 72.0).abs() < 0.01,
            "multiline field should be three lines tall, got {:?}",
            multi_rect
        );
        assert!(
            (secret_rect.height() - 24.0).abs() < 0.01,
            "password field should keep single-line geometry, got {:?}",
            secret_rect
        );
        // Masking: the literal secret must never appear as painted text,
        // while the plain single-line value does.
        let texts: Vec<String> = out
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(shape) => Some(shape.galley.job.text.clone()),
                _ => None,
            })
            .collect();
        assert!(
            texts.iter().any(|text| text.contains("alpha")),
            "single-line value should be painted, got {texts:?}"
        );
        assert!(
            !texts.iter().any(|text| text.contains("hunter2")),
            "password value must be masked, got {texts:?}"
        );
        out.textures_delta.clear();
    }
}
