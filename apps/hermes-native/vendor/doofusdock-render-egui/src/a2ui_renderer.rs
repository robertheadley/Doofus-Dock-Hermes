//! Native themed A2UI v1.0 surface renderer built over `CompiledThemeResources`
//! and `themed_widgets`.
//!
//! Renders mixed `basic_catalog` and `doofusdock_catalog` node graphs inside any
//! Dock panel, floating window, or scratchpad while preserving persistent focus/ID
//! stability across `@path` reactive updates and zero unthemed widget fallbacks.

use crate::compiled_theme::CompiledThemeResources;
#[cfg(feature = "markdown-rushdown")]
use crate::semantic_content_renderer::render_semantic_content;
use crate::themed_widgets::{
    themed_button, themed_button_with_emphasis, themed_checkbox, themed_dropdown,
    themed_level_meter, themed_radio, themed_rotary_dial, themed_slider, themed_statusbar,
    themed_surface_background, themed_text_input, themed_toolbar,
};
use doofus_ucm::{A2uiCatalog, A2uiComponentDef};
use doofusdock_core::{
    A2uiBoundValue, A2uiCallTarget, A2uiComponentNode, A2uiHostWidgetInput, A2uiPlacement,
    A2uiSurfaceState, MAX_A2UI_TREE_DEPTH, VisualEmphasis, evaluate_bound_value,
    export_doofusdock_a2ui_catalog,
};
#[cfg(feature = "markdown-rushdown")]
use doofusdock_core::{MAX_RUSHDOWN_MARKDOWN_BYTES, parse_markdown_rushdown};
use egui::{Align, Color32, Id, Layout, Rect, Response, Stroke, StrokeKind, Ui, vec2};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
#[cfg(feature = "markdown-rushdown")]
use std::sync::Arc;
use std::sync::OnceLock;
#[cfg(feature = "markdown-rushdown")]
use uuid::Uuid;

/// Live high-frequency stream payload bound to A2UI components by `stream_id`
/// (bypassing per-frame JSON patches).
#[derive(Clone, Debug, PartialEq)]
pub enum A2uiStreamFrame {
    Spectrum {
        bins_db: Vec<f32>,
        peak_hold_db: Vec<f32>,
    },
    Level {
        rms_db: f32,
        peak_db: f32,
    },
    Telemetry {
        value: String,
        unit: String,
        history: Vec<f32>,
    },
}

/// Host-supplied stream registry keyed by capability stream ID (e.g. `"audio.fft"`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct A2uiStreamData {
    streams: BTreeMap<String, A2uiStreamFrame>,
}

impl A2uiStreamData {
    pub fn insert(&mut self, stream_id: impl Into<String>, frame: A2uiStreamFrame) {
        self.streams.insert(stream_id.into(), frame);
    }

    pub fn get(&self, stream_id: &str) -> Option<&A2uiStreamFrame> {
        self.streams.get(stream_id)
    }

    pub fn remove(&mut self, stream_id: &str) -> Option<A2uiStreamFrame> {
        self.streams.remove(stream_id)
    }
}

/// User interaction intent emitted by an A2UI widget during a frame.
#[derive(Clone, Debug, PartialEq)]
pub enum A2uiWidgetEvent {
    DataPatch {
        path: String,
        value: Value,
    },
    InvokeCall {
        call_id: String,
        function: String,
        args: BTreeMap<String, A2uiBoundValue>,
    },
}

/// Summary telemetry and emitted events for one rendered A2UI surface frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct A2uiRenderReport {
    pub rendered_nodes: usize,
    pub theme_id: Option<String>,
    pub events: Vec<A2uiWidgetEvent>,
}

struct RenderTraversalCtx<'a> {
    surface: &'a A2uiSurfaceState,
    catalog: &'a A2uiCatalog,
    compiled_theme: Option<&'a mut CompiledThemeResources>,
    streams: Option<&'a A2uiStreamData>,
    visiting: BTreeSet<String>,
    events: Vec<A2uiWidgetEvent>,
    rendered_nodes: usize,
}

#[cfg(feature = "markdown-rushdown")]
#[derive(Clone, Debug, Default)]
struct SemanticMarkdownCache {
    source: String,
    document: Option<Arc<doofusdock_core::SemanticContentDocument>>,
    parse_error: Option<String>,
}

#[cfg(feature = "markdown-rushdown")]
fn semantic_markdown_cache_id(surface_id: &str, component_id: &str) -> Id {
    Id::unique(("a2ui-semantic-markdown", surface_id, component_id))
}

#[derive(Clone, Copy, Debug, Default)]
struct MenuBarNavigationState {
    focused_child_index: Option<usize>,
    focused_widget: Option<Id>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum A2uiRendererKind {
    Text,
    Button,
    ToggleButton,
    Tab,
    TextInput,
    Slider,
    RotaryDial,
    Checkbox,
    Radio,
    Dropdown,
    TabContainer,
    Panel,
    Row,
    MenuBar,
    Column,
    StatusBar,
    Collection,
    Spectrum,
    Meter,
    Telemetry,
    Transcript,
    Markdown,
    CodeDiff,
    ToolStatus,
    WindowControl,
}

fn a2ui_renderer_kind(ucm_id: &str) -> Option<A2uiRendererKind> {
    Some(match ucm_id {
        "ui.text" => A2uiRendererKind::Text,
        "ui.button" => A2uiRendererKind::Button,
        "ui.docking.tab" => A2uiRendererKind::Tab,
        "ui.text_input" => A2uiRendererKind::TextInput,
        "ui.slider" => A2uiRendererKind::Slider,
        "ui.rotary_dial" => A2uiRendererKind::RotaryDial,
        "ui.checkbox" => A2uiRendererKind::Checkbox,
        "ui.radio" => A2uiRendererKind::Radio,
        "ui.dropdown" => A2uiRendererKind::Dropdown,
        "ui.docking.container" => A2uiRendererKind::TabContainer,
        "ui.docking.panel" => A2uiRendererKind::Panel,
        "ui.toolbar" => A2uiRendererKind::Row,
        "ui.menu_bar" => A2uiRendererKind::MenuBar,
        "ui.column" | "ui.docking.splitter" | "ui.scroll_bar" => A2uiRendererKind::Column,
        "ui.statusbar" => A2uiRendererKind::StatusBar,
        "ui.list" | "ui.audio.playlist" | "ui.file.tree" => A2uiRendererKind::Collection,
        "ui.audio.spectrum" => A2uiRendererKind::Spectrum,
        "ui.meter" => A2uiRendererKind::Meter,
        "ui.telemetry.card" => A2uiRendererKind::Telemetry,
        "ui.agent.chat_transcript" => A2uiRendererKind::Transcript,
        "ui.document.markdown" => A2uiRendererKind::Markdown,
        "ui.document.code_diff" => A2uiRendererKind::CodeDiff,
        "ui.agent.tool_status" => A2uiRendererKind::ToolStatus,
        "ui.window_control" => A2uiRendererKind::WindowControl,
        _ => return None,
    })
}

fn component_renderer_kind(component: &A2uiComponentDef) -> Option<A2uiRendererKind> {
    if component.role.as_deref() == Some("toggle_button") {
        Some(A2uiRendererKind::ToggleButton)
    } else {
        a2ui_renderer_kind(&component.ucm_id)
    }
}

fn unsupported_renderer_message(ucm_id: &str) -> String {
    format!("[A2UI widget `{ucm_id}` is registered but has no compatible egui renderer]")
}

static BUILTIN_A2UI_CATALOG: OnceLock<Result<A2uiCatalog, String>> = OnceLock::new();

fn builtin_catalog_or_placeholder(ui: &mut Ui) -> Option<&'static A2uiCatalog> {
    match BUILTIN_A2UI_CATALOG
        .get_or_init(|| export_doofusdock_a2ui_catalog().map_err(|error| error.to_string()))
    {
        Ok(catalog) => Some(catalog),
        Err(error) => {
            ui.label(format!("[A2UI catalog unavailable: {error}]"));
            None
        }
    }
}

/// Convert renderer `A2uiWidgetEvent`s into host-agnostic `A2uiHostWidgetInput` actions.
pub fn a2ui_events_to_host_inputs(events: Vec<A2uiWidgetEvent>) -> Vec<A2uiHostWidgetInput> {
    events
        .into_iter()
        .map(|ev| match ev {
            A2uiWidgetEvent::DataPatch { path, value } => {
                A2uiHostWidgetInput::DataPatch { path, value }
            }
            A2uiWidgetEvent::InvokeCall {
                call_id,
                function,
                args,
            } => A2uiHostWidgetInput::InvokeCall {
                call_id,
                function,
                args,
                target: A2uiCallTarget::Auto,
            },
        })
        .collect()
}

/// Render an active `A2uiSurfaceState` inside a conversational/inline host turn container,
/// inheriting active `CompiledThemeResources` styling and delegating widget trees to `render_a2ui_surface`.
pub fn render_a2ui_surface_inline(
    ui: &mut Ui,
    surface: &A2uiSurfaceState,
    compiled_theme: Option<&mut CompiledThemeResources>,
    streams: Option<&A2uiStreamData>,
    max_height_px: Option<f32>,
) -> A2uiRenderReport {
    let Some(catalog) = builtin_catalog_or_placeholder(ui) else {
        return A2uiRenderReport {
            theme_id: compiled_theme.as_ref().map(|r| r.ir.theme_id.clone()),
            ..Default::default()
        };
    };
    render_a2ui_surface_inline_with_catalog(
        ui,
        surface,
        catalog,
        compiled_theme,
        streams,
        max_height_px,
    )
}

/// Inline-surface renderer using the exact UCM-derived catalog that validated the surface.
pub fn render_a2ui_surface_inline_with_catalog(
    ui: &mut Ui,
    surface: &A2uiSurfaceState,
    catalog: &A2uiCatalog,
    mut compiled_theme: Option<&mut CompiledThemeResources>,
    streams: Option<&A2uiStreamData>,
    max_height_px: Option<f32>,
) -> A2uiRenderReport {
    let height_cap = max_height_px
        .or(match surface.placement {
            A2uiPlacement::Inline {
                max_height_px: Some(h),
                ..
            } => Some(h as f32),
            _ => None,
        })
        .unwrap_or(360.0)
        .clamp(80.0, 2048.0);

    let fallback_fill = ui.visuals().widgets.noninteractive.bg_fill;
    let fallback_stroke = ui.visuals().widgets.noninteractive.bg_stroke.color;
    let mut report = A2uiRenderReport {
        rendered_nodes: 0,
        theme_id: compiled_theme.as_ref().map(|r| r.ir.theme_id.clone()),
        events: Vec::new(),
    };

    egui::Frame::new()
        .inner_margin(egui::Margin::same(8))
        .corner_radius(6.0)
        .stroke(Stroke::new(1.0, fallback_stroke))
        .show(ui, |ui| {
            let header_rect = Rect::from_min_size(
                ui.available_rect_before_wrap().min,
                vec2(ui.available_width().max(80.0), 22.0),
            );
            let _ = themed_surface_background(
                ui.painter(),
                header_rect,
                compiled_theme.as_deref_mut(),
                "panel",
                &["panel"],
                fallback_fill,
                fallback_stroke,
            );
            ui.horizontal(|ui| {
                let hdr = ui.label(egui::RichText::new(&surface.title).strong());
                hdr.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Heading, true, surface.title.as_str())
                });
            });
            ui.separator();
            egui::ScrollArea::vertical()
                .id_salt(("a2ui-inline-scroll", surface.surface_id.as_str()))
                .max_height(height_cap)
                .show(ui, |ui| {
                    report = render_a2ui_surface_with_catalog(
                        ui,
                        surface,
                        catalog,
                        compiled_theme,
                        streams,
                    );
                });
        });

    report
}

/// Render an active `A2uiSurfaceState` inside `ui` using active compiled theme widgets.
pub fn render_a2ui_surface(
    ui: &mut Ui,
    surface: &A2uiSurfaceState,
    compiled_theme: Option<&mut CompiledThemeResources>,
    streams: Option<&A2uiStreamData>,
) -> A2uiRenderReport {
    let Some(catalog) = builtin_catalog_or_placeholder(ui) else {
        return A2uiRenderReport {
            theme_id: compiled_theme.as_ref().map(|r| r.ir.theme_id.clone()),
            ..Default::default()
        };
    };
    render_a2ui_surface_with_catalog(ui, surface, catalog, compiled_theme, streams)
}

/// Render an active surface by resolving each protocol component through its canonical UCM ID.
/// Pass the same catalog that validated the surface to support extension catalogs.
pub fn render_a2ui_surface_with_catalog(
    ui: &mut Ui,
    surface: &A2uiSurfaceState,
    catalog: &A2uiCatalog,
    compiled_theme: Option<&mut CompiledThemeResources>,
    streams: Option<&A2uiStreamData>,
) -> A2uiRenderReport {
    let theme_id = compiled_theme.as_ref().map(|r| r.ir.theme_id.clone());
    let Some(root_id) = surface.root_id.as_deref() else {
        ui.label(format!(
            "A2UI Surface '{}' awaiting components...",
            surface.title
        ));
        return A2uiRenderReport {
            rendered_nodes: 0,
            theme_id,
            events: Vec::new(),
        };
    };

    let mut ctx = RenderTraversalCtx {
        surface,
        catalog,
        compiled_theme,
        streams,
        visiting: BTreeSet::new(),
        events: Vec::new(),
        rendered_nodes: 0,
    };
    render_node(ui, &mut ctx, root_id, 1);

    A2uiRenderReport {
        rendered_nodes: ctx.rendered_nodes,
        theme_id,
        events: ctx.events,
    }
}

fn render_node(ui: &mut Ui, ctx: &mut RenderTraversalCtx<'_>, node_id: &str, depth: usize) {
    if depth > MAX_A2UI_TREE_DEPTH || !ctx.visiting.insert(node_id.to_owned()) {
        return;
    }
    let Some(node) = ctx.surface.components.get(node_id).cloned() else {
        ctx.visiting.remove(node_id);
        return;
    };
    ctx.rendered_nodes += 1;

    let widget_id = ui
        .scope_id()
        .with(("a2ui", ctx.surface.surface_id.as_str(), node.id.as_str()));
    ui.push_id(widget_id, |ui| {
        render_component_inner(ui, ctx, &node, widget_id, depth);
    });

    ctx.visiting.remove(node_id);
}

fn render_component_inner(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    widget_id: Id,
    depth: usize,
) {
    let Some(component) = ctx
        .catalog
        .lookup_component(&node.catalog_id, &node.component_type)
    else {
        ui.label(format!(
            "[A2UI component is absent from catalog: {}:{}]",
            node.catalog_id, node.component_type
        ));
        return;
    };
    match component_renderer_kind(component) {
        Some(A2uiRendererKind::Text) => render_text(ui, ctx, node),
        Some(A2uiRendererKind::ToggleButton) => render_toggle_button(ui, ctx, node),
        Some(A2uiRendererKind::Button) => render_button(ui, ctx, node),
        Some(A2uiRendererKind::Tab) => render_tab(ui, ctx, node),
        Some(A2uiRendererKind::TextInput) => render_text_field(ui, ctx, node),
        Some(A2uiRendererKind::Slider) => render_slider(ui, ctx, node, widget_id),
        Some(A2uiRendererKind::RotaryDial) => render_rotary_dial(ui, ctx, node, widget_id),
        Some(A2uiRendererKind::Checkbox) => render_checkbox(ui, ctx, node),
        Some(A2uiRendererKind::Radio) => render_radio_group(ui, ctx, node),
        Some(A2uiRendererKind::Dropdown) => render_dropdown(ui, ctx, node, widget_id),
        Some(A2uiRendererKind::TabContainer) => render_tab_container(ui, ctx, node, depth),
        Some(A2uiRendererKind::Panel) => render_card_container(ui, ctx, node, depth),
        Some(A2uiRendererKind::Row) => render_row_container(ui, ctx, node, depth),
        Some(A2uiRendererKind::MenuBar) => render_menu_bar(ui, ctx, node, depth),
        Some(A2uiRendererKind::Column) => render_column_container(ui, ctx, node, depth),
        Some(A2uiRendererKind::StatusBar) => render_statusbar(ui, ctx, node, depth),
        Some(A2uiRendererKind::Collection) => render_list_or_collection(ui, ctx, node, depth),
        Some(A2uiRendererKind::Spectrum) => render_spectrum_display(ui, ctx, node),
        Some(A2uiRendererKind::Meter) => render_level_meter(ui, ctx, node),
        Some(A2uiRendererKind::Telemetry) => render_telemetry_card(ui, ctx, node, depth),
        Some(A2uiRendererKind::Transcript) => render_chat_transcript(ui, ctx, node, depth),
        Some(A2uiRendererKind::Markdown) => render_markdown_view(ui, ctx, node),
        Some(A2uiRendererKind::CodeDiff) => render_code_diff_view(ui, ctx, node),
        Some(A2uiRendererKind::ToolStatus) => render_tool_status_card(ui, ctx, node),
        Some(A2uiRendererKind::WindowControl) => render_window_control_button(ui, ctx, node),
        None => {
            ui.label(unsupported_renderer_message(&component.ucm_id));
        }
    }
}

fn resolved_prop(ctx: &RenderTraversalCtx<'_>, node: &A2uiComponentNode, key: &str) -> Value {
    node.props
        .get(key)
        .and_then(|bound| evaluate_bound_value(bound, &ctx.surface.data_model).ok())
        .unwrap_or(Value::Null)
}

fn prop_path(node: &A2uiComponentNode, key: &str) -> Option<String> {
    match node.props.get(key) {
        Some(A2uiBoundValue::Path { path }) => Some(path.clone()),
        _ => None,
    }
}

fn prop_str(ctx: &RenderTraversalCtx<'_>, node: &A2uiComponentNode, key: &str) -> String {
    let val = resolved_prop(ctx, node, key);
    if let Some(s) = val.as_str() {
        s.to_owned()
    } else if val.is_null() {
        String::new()
    } else {
        val.to_string()
    }
}

fn prop_f64(
    ctx: &RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    key: &str,
    default: f64,
) -> f64 {
    resolved_prop(ctx, node, key)
        .as_f64()
        .filter(|v| v.is_finite())
        .unwrap_or(default)
}

fn prop_bool(
    ctx: &RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    key: &str,
    default: bool,
) -> bool {
    resolved_prop(ctx, node, key).as_bool().unwrap_or(default)
}

fn paint_themed_frame(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    canonical_id: &str,
    add_contents: impl FnOnce(&mut Ui, &mut RenderTraversalCtx<'_>),
) {
    let fallback_fill = ui.visuals().widgets.inactive.bg_fill;
    let fallback_border = ui.visuals().widgets.inactive.bg_stroke.color;
    egui::Frame::new()
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            let rect = ui.available_rect_before_wrap();
            let preview_rect = Rect::from_min_size(rect.min, vec2(rect.width().max(40.0), 28.0));
            let _ = themed_surface_background(
                ui.painter(),
                preview_rect,
                ctx.compiled_theme.as_deref_mut(),
                canonical_id,
                &["panel"],
                fallback_fill,
                fallback_border,
            );
            add_contents(ui, ctx);
        });
}

fn render_text(ui: &mut Ui, ctx: &mut RenderTraversalCtx<'_>, node: &A2uiComponentNode) {
    let text = prop_str(ctx, node, "text");
    let variant = prop_str(ctx, node, "variant");
    let rich = match variant.as_str() {
        "title" => egui::RichText::new(text).strong().size(15.0),
        "caption" => egui::RichText::new(text).small(),
        "mono" => egui::RichText::new(text).monospace(),
        _ => egui::RichText::new(text),
    };
    ui.label(rich.color(ui.visuals().text_color()));
}

fn emit_action_if_present(
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    prop_name: &str,
) {
    if let Some(A2uiBoundValue::Call { function, args }) = node.props.get(prop_name) {
        ctx.events.push(A2uiWidgetEvent::InvokeCall {
            call_id: format!("ui_{}", node.id),
            function: function.clone(),
            args: args.clone(),
        });
    }
}

fn apply_accessible_label(
    ui: &Ui,
    ctx: &RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    resp: &egui::Response,
) {
    let custom = prop_str(ctx, node, "accessible_label");
    if !custom.trim().is_empty() {
        ui.ctx().accesskit_node_builder(resp.id, |n| {
            n.set_label(custom);
        });
    }
}

fn render_button(ui: &mut Ui, ctx: &mut RenderTraversalCtx<'_>, node: &A2uiComponentNode) {
    let _ = render_button_inner(ui, ctx, node, false);
}

fn render_button_inner(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,

    menu_keyboard_activation: bool,
) -> Response {
    let label = {
        let l = prop_str(ctx, node, "label");
        if l.is_empty() { node.id.clone() } else { l }
    };
    let disabled = prop_bool(ctx, node, "disabled", false);
    let selected = prop_bool(
        ctx,
        node,
        "selected",
        prop_bool(ctx, node, "pressed", false),
    );
    let emphasis = match prop_str(ctx, node, "emphasis").as_str() {
        "prominent" => VisualEmphasis::Prominent,
        "standard" => VisualEmphasis::Standard,
        _ => VisualEmphasis::Quiet,
    };
    let resp = themed_button_with_emphasis(
        ui,
        ctx.compiled_theme.as_deref_mut(),
        &label,
        selected,
        !disabled,
        emphasis,
    );
    let activated_by_keyboard = menu_keyboard_activation
        && resp.has_focus()
        && ui.input(|input| {
            input.key_pressed(egui::Key::Enter) || input.key_pressed(egui::Key::Space)
        });

    apply_accessible_label(ui, ctx, node, &resp);
    if resp.clicked() || activated_by_keyboard {
        emit_action_if_present(ctx, node, "action");
    }
    resp
}

fn render_toggle_button(ui: &mut Ui, ctx: &mut RenderTraversalCtx<'_>, node: &A2uiComponentNode) {
    let label = {
        let value = prop_str(ctx, node, "label");
        if value.is_empty() {
            node.id.clone()
        } else {
            value
        }
    };
    let path = prop_path(node, "pressed");
    let pressed = prop_bool(ctx, node, "pressed", false);
    let disabled = prop_bool(ctx, node, "disabled", false);
    let response = themed_button(
        ui,
        ctx.compiled_theme.as_deref_mut(),
        &label,
        pressed,
        !disabled,
    );
    apply_accessible_label(ui, ctx, node, &response);
    if response.clicked() {
        if let Some(path) = path {
            ctx.events.push(A2uiWidgetEvent::DataPatch {
                path,
                value: Value::Bool(!pressed),
            });
        }
        emit_action_if_present(ctx, node, "action");
    }
}

fn render_tab(ui: &mut Ui, ctx: &mut RenderTraversalCtx<'_>, node: &A2uiComponentNode) {
    let label = {
        let value = prop_str(ctx, node, "label");
        if value.is_empty() {
            node.id.clone()
        } else {
            value
        }
    };
    let selected = prop_bool(ctx, node, "selected", false);
    let disabled = prop_bool(ctx, node, "disabled", false);
    let response = themed_button(
        ui,
        ctx.compiled_theme.as_deref_mut(),
        &label,
        selected,
        !disabled,
    );
    apply_accessible_label(ui, ctx, node, &response);
    ui.ctx().accesskit_node_builder(response.id, |builder| {
        builder.set_role(accesskit::Role::Tab);
    });
    if response.clicked() {
        emit_action_if_present(ctx, node, "action");
    }
}

fn render_tab_container(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    depth: usize,
) {
    let children = node.children.clone();
    let response = ui.horizontal(|ui| {
        for child_id in children {
            render_node(ui, ctx, &child_id, depth + 1);
        }
    });
    ui.ctx()
        .accesskit_node_builder(response.response.id, |builder| {
            builder.set_role(accesskit::Role::TabList);
        });
}

fn render_window_control_button(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
) {
    let label = {
        let l = prop_str(ctx, node, "label");
        if l.is_empty() { "x".into() } else { l }
    };
    let resp = themed_button(ui, ctx.compiled_theme.as_deref_mut(), &label, false, true);
    apply_accessible_label(ui, ctx, node, &resp);
    if resp.clicked() {
        emit_action_if_present(ctx, node, "action");
    }
}

fn render_text_field(ui: &mut Ui, ctx: &mut RenderTraversalCtx<'_>, node: &A2uiComponentNode) {
    let mut text = prop_str(ctx, node, "value");
    let before = text.clone();
    let placeholder = prop_str(ctx, node, "placeholder");
    let hint = if placeholder.is_empty() {
        node.id.as_str()
    } else {
        placeholder.as_str()
    };
    let resp = themed_text_input(
        ui,
        ctx.compiled_theme.as_deref_mut(),
        &mut text,
        hint,
        ui.available_width().clamp(120.0, 260.0),
    );
    apply_accessible_label(ui, ctx, node, &resp);
    if (resp.changed() || text != before)
        && let Some(path) = prop_path(node, "value")
    {
        ctx.events.push(A2uiWidgetEvent::DataPatch {
            path,
            value: Value::String(text),
        });
    }
}

fn render_slider(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    widget_id: Id,
) {
    let min = prop_f64(ctx, node, "min", 0.0);
    let max = prop_f64(ctx, node, "max", 1.0);
    let span = (max - min).abs().max(1e-6);
    let current = prop_f64(ctx, node, "value", min);
    let mut norm = (((current - min) / span) as f32).clamp(0.0, 1.0);
    let before = norm;
    let label = {
        let l = prop_str(ctx, node, "label");
        if l.is_empty() { node.id.clone() } else { l }
    };
    ui.horizontal(|ui| {
        ui.label(label.as_str());
        let resp = themed_slider(
            ui,
            ctx.compiled_theme.as_deref_mut(),
            widget_id.with("slider"),
            &mut norm,
            &label,
            vec2(150.0, 22.0),
        );
        apply_accessible_label(ui, ctx, node, &resp);
        if (resp.changed() || (norm - before).abs() > 1e-5)
            && let Some(path) = prop_path(node, "value")
        {
            let mapped = min + f64::from(norm) * (max - min);
            ctx.events.push(A2uiWidgetEvent::DataPatch {
                path,
                value: json!((mapped * 1000.0).round() / 1000.0),
            });
        }
    });
}

fn render_rotary_dial(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    widget_id: Id,
) {
    let min = prop_f64(ctx, node, "min", 0.0);
    let max = prop_f64(ctx, node, "max", 1.0);
    let span = (max - min).abs().max(1e-6);
    let current = prop_f64(ctx, node, "value", min);
    let mut norm = (((current - min) / span) as f32).clamp(0.0, 1.0);
    let before = norm;
    let label = {
        let l = prop_str(ctx, node, "label");
        if l.is_empty() { node.id.clone() } else { l }
    };
    ui.vertical(|ui| {
        let resp = themed_rotary_dial(
            ui,
            ctx.compiled_theme.as_deref_mut(),
            widget_id.with("dial"),
            &mut norm,
            &label,
            34.0,
        );
        apply_accessible_label(ui, ctx, node, &resp);
        ui.label(egui::RichText::new(format!("{label}: {current:.1}")).small());
        if (resp.changed() || (norm - before).abs() > 1e-5)
            && let Some(path) = prop_path(node, "value")
        {
            let mapped = min + f64::from(norm) * (max - min);
            ctx.events.push(A2uiWidgetEvent::DataPatch {
                path,
                value: json!((mapped * 1000.0).round() / 1000.0),
            });
        }
    });
}

fn render_checkbox(ui: &mut Ui, ctx: &mut RenderTraversalCtx<'_>, node: &A2uiComponentNode) {
    let mut checked = prop_bool(ctx, node, "checked", false);
    let before = checked;
    let label = {
        let l = prop_str(ctx, node, "label");
        if l.is_empty() { node.id.clone() } else { l }
    };
    // `enabled` is the canonical UCM property; retain A2UI's established
    // `disabled` spelling as a compatibility alias with disable taking priority.
    let enabled = prop_bool(ctx, node, "enabled", true) && !prop_bool(ctx, node, "disabled", false);
    let resp = ui
        .add_enabled_ui(enabled, |ui| {
            themed_checkbox(ui, ctx.compiled_theme.as_deref_mut(), &mut checked, &label)
        })
        .inner;
    apply_accessible_label(ui, ctx, node, &resp);
    if (resp.changed() || checked != before)
        && let Some(path) = prop_path(node, "checked")
    {
        ctx.events.push(A2uiWidgetEvent::DataPatch {
            path,
            value: Value::Bool(checked),
        });
    }
}

fn render_radio_group(ui: &mut Ui, ctx: &mut RenderTraversalCtx<'_>, node: &A2uiComponentNode) {
    let options: Vec<String> = resolved_prop(ctx, node, "options")
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let current = prop_str(ctx, node, "value");
    let path = prop_path(node, "value");
    ui.horizontal_wrapped(|ui| {
        for opt in options {
            let selected = opt == current;
            if themed_radio(ui, ctx.compiled_theme.as_deref_mut(), selected, &opt).clicked()
                && let Some(ref p) = path
            {
                ctx.events.push(A2uiWidgetEvent::DataPatch {
                    path: p.clone(),
                    value: Value::String(opt),
                });
            }
        }
    });
}

fn render_dropdown(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    widget_id: Id,
) {
    let options: Vec<String> = resolved_prop(ctx, node, "options")
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let current = prop_str(ctx, node, "value");
    let display = if current.is_empty() {
        "Select...".to_owned()
    } else {
        current.clone()
    };
    let path = prop_path(node, "value");
    let mut chosen = None;
    let dd_resp = themed_dropdown(
        ui,
        ctx.compiled_theme.as_deref_mut(),
        widget_id.with("dropdown"),
        &display,
        140.0,
        |ui, mut res| {
            for opt in &options {
                if themed_button(ui, res.as_deref_mut(), opt, opt == &current, true).clicked() {
                    chosen = Some(opt.clone());
                }
            }
        },
    );
    apply_accessible_label(ui, ctx, node, &dd_resp);
    if let (Some(opt), Some(p)) = (chosen, path) {
        ctx.events.push(A2uiWidgetEvent::DataPatch {
            path: p,
            value: Value::String(opt),
        });
    }
}

fn render_card_container(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    depth: usize,
) {
    let title = prop_str(ctx, node, "title");
    let children = node.children.clone();
    paint_themed_frame(ui, ctx, "panel", |ui, ctx| {
        ui.vertical(|ui| {
            if !title.is_empty() {
                ui.label(egui::RichText::new(title).strong());
                ui.add_space(4.0);
            }
            for child_id in children {
                render_node(ui, ctx, &child_id, depth + 1);
            }
        });
    });
}

fn render_row_container(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    depth: usize,
) {
    let is_toolbar = ctx
        .catalog
        .lookup_component(&node.catalog_id, &node.component_type)
        .is_some_and(|component| component.role.as_deref() == Some("toolbar"));
    let children = node.children.clone();
    let avail = ui.available_rect_before_wrap();
    if is_toolbar {
        let tb_rect = Rect::from_min_size(avail.min, vec2(avail.width().max(40.0), 30.0));
        let _ = themed_toolbar(
            ui.painter(),
            tb_rect,
            ctx.compiled_theme.as_deref_mut(),
            ui.visuals().widgets.inactive.bg_fill,
            ui.visuals().widgets.inactive.bg_stroke.color,
        );
    }
    ui.horizontal_wrapped(|ui| {
        for child_id in children {
            render_node(ui, ctx, &child_id, depth + 1);
        }
    });
}

fn render_menu_bar(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    depth: usize,
) {
    let enabled = prop_bool(ctx, node, "enabled", true);
    let children = node.children.clone();
    let navigation_id = ui.scope_id().with((
        "a2ui_menu_bar_navigation",
        ctx.surface.surface_id.as_str(),
        node.id.as_str(),
    ));
    let mut navigation = ui
        .ctx()
        .data(|data| data.get_temp::<MenuBarNavigationState>(navigation_id))
        .unwrap_or_default();
    let focused_widget = ui.ctx().memory(|memory| memory.focused());
    let menu_has_focus = navigation
        .focused_widget
        .is_some_and(|widget_id| Some(widget_id) == focused_widget);
    let enabled_buttons = children
        .iter()
        .enumerate()
        .filter_map(|(index, child_id)| {
            let child = ctx.surface.components.get(child_id)?;
            let component = ctx
                .catalog
                .lookup_component(&child.catalog_id, &child.component_type)?;
            (component_renderer_kind(component) == Some(A2uiRendererKind::Button)
                && !prop_bool(ctx, child, "disabled", false))
            .then_some(index)
        })
        .collect::<Vec<_>>();

    let navigation_key = if enabled && menu_has_focus {
        ui.input_mut(|input| {
            [egui::Key::Home, egui::Key::End]
                .into_iter()
                .find(|key| input.consume_key(egui::Modifiers::NONE, *key))
        })
    } else {
        None
    };
    let focus_request = navigation_key.and_then(|key| match key {
        egui::Key::Home => enabled_buttons.first().copied(),
        egui::Key::End => enabled_buttons.last().copied(),
        _ => None,
    });
    let avail = ui.available_rect_before_wrap();
    let size = vec2(avail.width().max(40.0), 32.0);
    let rect = Rect::from_min_size(avail.min, size);
    let _ = themed_surface_background(
        ui.painter(),
        rect,
        ctx.compiled_theme.as_deref_mut(),
        "menu_bar",
        &["toolbar"],
        ui.visuals().widgets.inactive.bg_fill,
        ui.visuals().widgets.inactive.bg_stroke.color,
    );
    let mut focus_target = None;
    let mut focused_child = None;
    let response = ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
        ui.add_enabled_ui(enabled, |ui| {
            ui.horizontal(|ui| {
                for (index, child_id) in children.iter().enumerate() {
                    if let Some(child) = ctx.surface.components.get(child_id).cloned()
                        && let Some(component) = ctx
                            .catalog
                            .lookup_component(&child.catalog_id, &child.component_type)
                        && component_renderer_kind(component) == Some(A2uiRendererKind::Button)
                    {
                        if depth + 1 > MAX_A2UI_TREE_DEPTH || !ctx.visiting.insert(child_id.clone())
                        {
                            continue;
                        }
                        ctx.rendered_nodes += 1;
                        let widget_id = ui.scope_id().with((
                            "a2ui",
                            ctx.surface.surface_id.as_str(),
                            child.id.as_str(),
                        ));
                        let button_response =
                            ui.push_id(widget_id, |ui| render_button_inner(ui, ctx, &child, true));
                        if button_response.inner.has_focus() {
                            focused_child = Some((index, button_response.inner.id));
                        }
                        if button_response.inner.clicked() || focus_request == Some(index) {
                            focus_target = Some((index, button_response.inner.id));
                        }
                        ctx.visiting.remove(child_id);
                    } else {
                        render_node(ui, ctx, child_id, depth + 1);
                    }
                }
            });
        });
    });
    if !enabled {
        navigation = MenuBarNavigationState::default();
    } else if let Some((index, widget_id)) = focus_target.or(focused_child) {
        // Apply focus after every child has been rendered so egui traversal cannot replace
        // the requested target later in the same frame.
        ui.ctx()
            .memory_mut(|memory| memory.request_focus(widget_id));
        navigation.focused_child_index = Some(index);
        navigation.focused_widget = Some(widget_id);
    }
    ui.ctx()
        .data_mut(|data| data.insert_temp(navigation_id, navigation));
    let accessible_name = prop_str(ctx, node, "accessible_name");
    ui.ctx()
        .accesskit_node_builder(response.response.id, |builder| {
            builder.set_role(accesskit::Role::MenuBar);
            if !accessible_name.trim().is_empty() {
                builder.set_label(accessible_name);
            }
            if !enabled {
                builder.set_disabled();
            }
        });
}

fn render_column_container(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    depth: usize,
) {
    let children = node.children.clone();
    ui.vertical(|ui| {
        for child_id in children {
            render_node(ui, ctx, &child_id, depth + 1);
        }
    });
}

fn render_statusbar(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    depth: usize,
) {
    let avail = ui.available_rect_before_wrap();
    let bar_rect = Rect::from_min_size(avail.min, vec2(avail.width().max(40.0), 24.0));
    let _ = themed_statusbar(
        ui.painter(),
        bar_rect,
        ctx.compiled_theme.as_deref_mut(),
        ui.visuals().widgets.inactive.bg_fill,
        ui.visuals().widgets.inactive.bg_stroke.color,
    );
    let children = node.children.clone();
    ui.horizontal(|ui| {
        let text = prop_str(ctx, node, "text");
        if !text.is_empty() {
            ui.label(egui::RichText::new(text).small());
        }
        for child_id in children {
            render_node(ui, ctx, &child_id, depth + 1);
        }
    });
}

fn render_list_or_collection(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    depth: usize,
) {
    let children = node.children.clone();
    if !children.is_empty() {
        ui.vertical(|ui| {
            for child_id in children {
                render_node(ui, ctx, &child_id, depth + 1);
            }
        });
        return;
    }

    let widget_ucm_id = ctx
        .catalog
        .lookup_component(&node.catalog_id, &node.component_type)
        .map(|component| component.ucm_id.as_str());
    if widget_ucm_id == Some("ui.file.tree") {
        render_file_tree(ui, ctx, node);
        return;
    }

    let items_key = if node.props.contains_key("nodes") {
        "nodes"
    } else {
        "items"
    };
    let sel_key = match widget_ucm_id {
        Some("ui.audio.playlist") => "active_index",
        Some("ui.file.tree") => "selected_path",
        _ => "selection_index",
    };
    let sel_path = prop_path(node, sel_key);
    let selected_idx = resolved_prop(ctx, node, sel_key)
        .as_u64()
        .map(|u| u as usize);
    let selected_str = prop_str(ctx, node, sel_key);

    let items: Vec<String> = resolved_prop(ctx, node, items_key)
        .as_array()
        .map(|arr| {
            arr.iter()
                .map(|v| {
                    v.as_str()
                        .map(str::to_owned)
                        .unwrap_or_else(|| v.to_string())
                })
                .collect()
        })
        .unwrap_or_default();

    ui.vertical(|ui| {
        for (idx, item) in items.iter().enumerate() {
            let is_sel =
                selected_idx == Some(idx) || (!selected_str.is_empty() && selected_str == *item);
            if themed_button(ui, ctx.compiled_theme.as_deref_mut(), item, is_sel, true).clicked()
                && let Some(ref p) = sel_path
            {
                let value = if sel_key == "selected_path" {
                    Value::String(item.clone())
                } else {
                    json!(idx)
                };
                ctx.events.push(A2uiWidgetEvent::DataPatch {
                    path: p.clone(),
                    value,
                });
            }
        }
    });
}

#[derive(Default)]
struct FileTreeBranch {
    children: BTreeMap<String, FileTreeBranch>,
    file_path: Option<String>,
}

fn file_tree_path_segments(path: &str) -> impl Iterator<Item = &str> {
    path.split(['/', '\\']).filter(|part| !part.is_empty())
}

fn insert_file_tree_path(root: &mut FileTreeBranch, path: &str) {
    let mut parts = file_tree_path_segments(path).peekable();
    let mut branch = root;
    while let Some(part) = parts.next() {
        branch = branch.children.entry(part.to_owned()).or_default();
        if parts.peek().is_none() {
            branch.file_path = Some(path.to_owned());
        }
    }
}

fn file_tree_folder_label(label: &str, branch: &FileTreeBranch) -> String {
    if branch.file_path.is_some() {
        format!("{label}/")
    } else {
        label.to_owned()
    }
}

fn file_tree_open_event(node: &A2uiComponentNode, path: &str) -> Option<A2uiWidgetEvent> {
    let Some(A2uiBoundValue::Call { function, args }) = node.props.get("on_open") else {
        return None;
    };
    let mut args = args.clone();
    args.insert(
        "path".into(),
        A2uiBoundValue::Literal(Value::String(path.to_owned())),
    );
    Some(A2uiWidgetEvent::InvokeCall {
        call_id: format!("ui_{}_open", node.id),
        function: function.clone(),
        args,
    })
}

fn render_file_tree(ui: &mut Ui, ctx: &mut RenderTraversalCtx<'_>, node: &A2uiComponentNode) {
    let selected_path = prop_str(ctx, node, "selected_path");
    let selected_path_binding = prop_path(node, "selected_path");
    let mut root = FileTreeBranch::default();
    if let Some(paths) = resolved_prop(ctx, node, "nodes").as_array() {
        for path in paths.iter().filter_map(Value::as_str) {
            insert_file_tree_path(&mut root, path);
        }
    }
    render_file_tree_branch(
        ui,
        ctx,
        node,
        &root,
        &selected_path,
        selected_path_binding.as_deref(),
    );
}

fn render_file_tree_branch(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    branch: &FileTreeBranch,
    selected_path: &str,
    selected_path_binding: Option<&str>,
) {
    for (label, child) in &branch.children {
        if let Some(path) = &child.file_path {
            let response = ui.selectable_label(selected_path == path, label);
            if response.clicked()
                && let Some(path_binding) = selected_path_binding
            {
                ctx.events.push(A2uiWidgetEvent::DataPatch {
                    path: path_binding.to_owned(),
                    value: Value::String(path.clone()),
                });
            }
            if response.double_clicked()
                && let Some(event) = file_tree_open_event(node, path)
            {
                ctx.events.push(event);
            }
        }

        if !child.children.is_empty() {
            let folder_label = file_tree_folder_label(label, child);
            ui.collapsing(folder_label, |ui| {
                render_file_tree_branch(ui, ctx, node, child, selected_path, selected_path_binding);
            });
        }
    }
}

fn render_spectrum_display(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
) {
    let stream_id = prop_str(ctx, node, "stream_id");
    let desired = vec2(ui.available_width().clamp(160.0, 360.0), 72.0);
    let (rect, _) = ui.allocate_exact_size(desired, egui::Sense::hover());
    let _ = themed_surface_background(
        ui.painter(),
        rect,
        ctx.compiled_theme.as_deref_mut(),
        "meter",
        &["panel"],
        ui.visuals().extreme_bg_color,
        ui.visuals().widgets.inactive.bg_stroke.color,
    );
    let accent = ui.visuals().selection.stroke.color;
    if let Some(A2uiStreamFrame::Spectrum { bins_db, .. }) =
        ctx.streams.and_then(|s| s.get(&stream_id))
        && !bins_db.is_empty()
    {
        let inner = rect.shrink(4.0);
        let bar_w = (inner.width() / bins_db.len() as f32).max(2.0);
        for (i, db) in bins_db.iter().enumerate() {
            let norm = ((*db + 60.0) / 60.0).clamp(0.05, 1.0);
            let h = inner.height() * norm;
            let bar_rect = Rect::from_min_max(
                egui::pos2(inner.min.x + i as f32 * bar_w + 1.0, inner.max.y - h),
                egui::pos2(inner.min.x + (i + 1) as f32 * bar_w - 1.0, inner.max.y),
            );
            ui.painter().rect_filled(bar_rect, 1.0, accent);
        }
    } else {
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            format!("Spectrum stream: {stream_id}"),
            egui::FontId::proportional(11.0),
            ui.visuals().text_color(),
        );
    }
}

fn render_level_meter(ui: &mut Ui, ctx: &mut RenderTraversalCtx<'_>, node: &A2uiComponentNode) {
    let stream_id = prop_str(ctx, node, "stream_id");
    let rms_norm = match ctx.streams.and_then(|s| s.get(&stream_id)) {
        Some(A2uiStreamFrame::Level { rms_db, .. }) => ((*rms_db + 60.0) / 60.0).clamp(0.0, 1.0),
        _ => (prop_f64(ctx, node, "value", 0.0) as f32).clamp(0.0, 1.0),
    };
    let _ = themed_level_meter(ui, ctx.compiled_theme.as_deref_mut(), rms_norm);
}

fn render_telemetry_card(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    depth: usize,
) {
    let title = prop_str(ctx, node, "title");
    let stream_id = prop_str(ctx, node, "stream_id");
    let (value, unit) = if let Some(A2uiStreamFrame::Telemetry { value, unit, .. }) =
        ctx.streams.and_then(|s| s.get(&stream_id))
    {
        (value.clone(), unit.clone())
    } else {
        (prop_str(ctx, node, "value"), prop_str(ctx, node, "unit"))
    };
    let children = node.children.clone();
    paint_themed_frame(ui, ctx, "panel", |ui, ctx| {
        ui.vertical(|ui| {
            ui.label(egui::RichText::new(title).small());
            let metric_line = if unit.is_empty() {
                value
            } else {
                format!("{value} {unit}")
            };
            ui.label(
                egui::RichText::new(metric_line)
                    .strong()
                    .size(16.0)
                    .color(ui.visuals().selection.stroke.color),
            );
            for child_id in children {
                render_node(ui, ctx, &child_id, depth + 1);
            }
        });
    });
}

fn render_chat_transcript(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    depth: usize,
) {
    let messages = resolved_prop(ctx, node, "messages")
        .as_array()
        .cloned()
        .unwrap_or_default();
    let children = node.children.clone();
    paint_themed_frame(ui, ctx, "panel", |ui, ctx| {
        ui.vertical(|ui| {
            for msg in messages {
                let role = msg.get("role").and_then(|v| v.as_str()).unwrap_or("agent");
                let content = msg.get("content").and_then(|v| v.as_str()).unwrap_or("");
                ui.label(egui::RichText::new(format!("[{role}] {content}")));
            }
            for child_id in children {
                render_node(ui, ctx, &child_id, depth + 1);
            }
        });
    });
}

fn render_markdown_view(ui: &mut Ui, ctx: &mut RenderTraversalCtx<'_>, node: &A2uiComponentNode) {
    let md = prop_str(ctx, node, "markdown");
    #[cfg(feature = "markdown-rushdown")]
    if md.len() <= MAX_RUSHDOWN_MARKDOWN_BYTES {
        let cache_id = semantic_markdown_cache_id(&ctx.surface.surface_id, &node.id);
        let document = ui.ctx().data_mut(|data| {
            let cache = data.get_temp_mut_or_default::<SemanticMarkdownCache>(cache_id);
            if cache.source != md || (cache.document.is_none() && cache.parse_error.is_none()) {
                cache.source.clone_from(&md);
                let identity = format!("a2ui://{}/{}", ctx.surface.surface_id, node.id);
                let document_id = format!(
                    "a2ui-{}",
                    Uuid::new_v5(&Uuid::NAMESPACE_URL, identity.as_bytes())
                );
                match parse_markdown_rushdown(document_id, &md) {
                    Ok(document) => {
                        cache.document = Some(Arc::new(document));
                        cache.parse_error = None;
                    }
                    Err(error) => {
                        cache.document = None;
                        cache.parse_error = Some(error.to_string());
                    }
                }
            }
            cache.document.clone()
        });
        if let Some(document) = document
            && render_semantic_content(ui, &document).is_ok()
        {
            return;
        }
    }
    // Keep the existing inert raw-text behavior when the optional parser is
    // disabled, the source exceeds its cap, or a construct is unsupported.
    ui.add(egui::Label::new(egui::RichText::new(md).color(ui.visuals().text_color())).wrap());
}

fn render_code_diff_view(ui: &mut Ui, ctx: &mut RenderTraversalCtx<'_>, node: &A2uiComponentNode) {
    let file_path = prop_str(ctx, node, "file_path");
    let patch = prop_str(ctx, node, "patch");
    ui.vertical(|ui| {
        ui.label(egui::RichText::new(file_path).monospace().strong());
        for line in patch.lines().take(64) {
            let color = if line.starts_with('+') {
                Color32::from_rgb(120, 210, 140)
            } else if line.starts_with('-') {
                Color32::from_rgb(230, 120, 120)
            } else {
                ui.visuals().text_color()
            };
            ui.label(egui::RichText::new(line).monospace().color(color));
        }
    });
}

fn render_tool_status_card(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
) {
    let tool = prop_str(ctx, node, "tool_name");
    let status = prop_str(ctx, node, "status");
    let summary = prop_str(ctx, node, "summary");
    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
        let badge_col = match status.as_str() {
            "ok" => Color32::from_rgb(90, 190, 120),
            "error" => Color32::from_rgb(220, 90, 90),
            "running" => ui.visuals().selection.stroke.color,
            _ => ui.visuals().text_color(),
        };
        let (dot_rect, _) = ui.allocate_exact_size(vec2(10.0, 10.0), egui::Sense::hover());
        ui.painter()
            .circle_filled(dot_rect.center(), 4.0, badge_col);
        ui.painter().rect_stroke(
            dot_rect,
            2.0,
            Stroke::new(0.5, badge_col),
            StrokeKind::Inside,
        );
        ui.label(egui::RichText::new(format!("{tool} [{status}]")).strong());
        if !summary.is_empty() {
            ui.label(summary);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use doofusdock_core::{A2uiMessage, A2uiSurfaceAdapter, export_doofusdock_a2ui_catalog};
    #[cfg(feature = "markdown-rushdown")]
    use doofusdock_core::{SemanticBlock, SemanticInlineKind};
    use std::path::Path;

    #[test]
    fn declared_a2ui_egui_renderers_have_dispatch_and_unsupported_ids_are_explicit() {
        let catalog = export_doofusdock_a2ui_catalog().unwrap();
        let mut declared = BTreeSet::new();
        for component in catalog.components.values() {
            for renderer in &component.renderer_compatibility {
                if renderer.backend == "egui" && renderer.entry_point.starts_with("a2ui_renderer::")
                {
                    declared.insert(component.ucm_id.as_str());
                }
            }
        }
        assert!(
            !declared.is_empty(),
            "catalog must declare its A2UI renderer coverage"
        );
        for widget_id in declared {
            assert!(
                a2ui_renderer_kind(widget_id).is_some(),
                "UCM declares A2UI egui renderer support for {widget_id}, but dispatch has no handler"
            );
        }

        for widget_id in [
            "ui.audio.oscilloscope",
            "ui.clock.readout",
            "ui.text.marquee",
        ] {
            assert_eq!(a2ui_renderer_kind(widget_id), None);
            assert!(unsupported_renderer_message(widget_id).contains(widget_id));
        }
    }

    #[test]
    fn partial_surface_catalog_entries_match_their_a2ui_dispatch_and_limitations() {
        use doofus_ucm::WidgetImplementationMaturity::Partial;

        let catalog = export_doofusdock_a2ui_catalog().unwrap();
        for (ucm_id, expected_kind, limitation) in [
            (
                "ui.meter",
                A2uiRendererKind::Meter,
                "without peak-hold or segmented display semantics",
            ),
            ("ui.toolbar", A2uiRendererKind::Row, ""),
            ("ui.statusbar", A2uiRendererKind::StatusBar, ""),
            (
                "ui.menu_bar",
                A2uiRendererKind::MenuBar,
                "nested submenus, mnemonic handling, and menu keyboard navigation",
            ),
            (
                "ui.scroll_bar",
                A2uiRendererKind::Column,
                "does not render or operate a scrollbar",
            ),
        ] {
            assert_eq!(a2ui_renderer_kind(ucm_id), Some(expected_kind), "{ucm_id}");
            let component = catalog
                .components
                .values()
                .find(|component| component.ucm_id == ucm_id)
                .unwrap_or_else(|| panic!("missing A2UI component for {ucm_id}"));
            let renderer = component
                .renderer_compatibility
                .iter()
                .find(|renderer| renderer.backend == "egui")
                .unwrap_or_else(|| panic!("missing egui compatibility for {ucm_id}"));
            assert_eq!(renderer.maturity, Partial, "{ucm_id}");
            if !limitation.is_empty() {
                assert!(
                    renderer
                        .limitations
                        .iter()
                        .any(|item| item.contains(limitation)),
                    "A2UI metadata for {ucm_id} must disclose `{limitation}`"
                );
            }
        }
    }

    #[test]
    fn a2ui_level_meter_uses_stream_rms_and_keeps_zero_default() {
        let catalog = export_doofusdock_a2ui_catalog().unwrap();
        let mut adapter = A2uiSurfaceAdapter::new(catalog, vec![]).unwrap();
        let stream = [
            json!({
                "type": "createSurface",
                "version": "1.0",
                "surface_id": "meter_contract",
                "title": "Meter contract",
                "catalog_ids": ["doofusdock_catalog"],
                "placement": { "mode": "docked" }
            })
            .to_string(),
            json!({
                "type": "updateComponents",
                "surface_id": "meter_contract",
                "root_id": "meter",
                "components": [{
                    "id": "meter",
                    "catalog_id": "doofusdock_catalog",
                    "component_type": "LevelMeter",
                    "props": { "stream_id": "audio.level" }
                }]
            })
            .to_string(),
        ]
        .join("\n");
        adapter.apply_jsonl_stream(&stream, None).unwrap();
        let surface = adapter.surface("meter_contract").unwrap().clone();
        let mut streams = A2uiStreamData::default();
        streams.insert(
            "audio.level",
            A2uiStreamFrame::Level {
                rms_db: -14.0,
                peak_db: -4.0,
            },
        );
        let ctx = egui::Context::default();
        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(400.0, 100.0));
        let mut accent = Color32::TRANSPARENT;
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            &mut |ui: &mut Ui| {
                accent = ui.visuals().selection.stroke.color;
                render_a2ui_surface(ui, &surface, None, Some(&streams));
            },
        );
        let fill_width = out
            .shapes
            .iter()
            .find_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape)
                    if shape.fill == accent && (shape.rect.height() - 14.0).abs() < 0.01 =>
                {
                    Some(shape.rect.width())
                }
                _ => None,
            })
            .expect("A2UI stream meter should paint its RMS fill");
        let expected = 276.0 * ((-14.0_f32 + 60.0) / 60.0);
        assert!(
            (fill_width - expected).abs() < 0.02,
            "{fill_width} != {expected}"
        );
        out.textures_delta.clear();

        // An omitted stream and omitted value retain the historical zero default.
        let mut out = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            &mut |ui: &mut Ui| {
                render_a2ui_surface(ui, &surface, None, None);
            },
        );
        assert!(out.shapes.iter().all(|clipped| match &clipped.shape {
            egui::Shape::Rect(shape)
                if (shape.rect.height() - 14.0).abs() < 0.01 && shape.fill == accent =>
            {
                shape.rect.width() <= 0.01
            }
            _ => true,
        }));
        out.textures_delta.clear();
    }

    #[test]
    fn toggle_button_alias_keeps_toggle_dispatch_when_pressed_is_omitted() {
        let catalog = export_doofusdock_a2ui_catalog().unwrap();
        let toggle = catalog
            .lookup_component("doofusdock_catalog", "ToggleButton")
            .expect("legacy ToggleButton catalog name remains available");
        assert_eq!(toggle.ucm_id, "ui.button");
        assert_eq!(toggle.role.as_deref(), Some("toggle_button"));
        assert_eq!(
            component_renderer_kind(toggle),
            Some(A2uiRendererKind::ToggleButton),
            "toggle dispatch is catalog-driven and does not depend on a pressed property instance"
        );

        let button = catalog
            .lookup_component("basic_catalog", "Button")
            .expect("basic Button catalog name remains available");
        assert_eq!(
            component_renderer_kind(button),
            Some(A2uiRendererKind::Button)
        );
    }

    #[test]
    fn file_tree_paths_build_nested_branches_and_keep_original_paths() {
        let mut root = FileTreeBranch::default();
        for path in ["src/main.rs", "src/lib.rs", "Cargo.toml"] {
            insert_file_tree_path(&mut root, path);
        }

        assert_eq!(
            root.children["Cargo.toml"].file_path.as_deref(),
            Some("Cargo.toml")
        );
        let src = &root.children["src"];
        assert!(src.file_path.is_none());
        assert_eq!(
            src.children["lib.rs"].file_path.as_deref(),
            Some("src/lib.rs")
        );
        assert_eq!(
            src.children["main.rs"].file_path.as_deref(),
            Some("src/main.rs")
        );
    }

    #[test]
    fn file_tree_disambiguates_a_file_that_is_also_a_folder() {
        let mut root = FileTreeBranch::default();
        insert_file_tree_path(&mut root, "src");
        insert_file_tree_path(&mut root, "src/main.rs");

        let src = &root.children["src"];
        assert_eq!(src.file_path.as_deref(), Some("src"));
        assert!(src.children.contains_key("main.rs"));
        assert_eq!(file_tree_folder_label("src", src), "src/");
    }

    #[test]
    fn file_tree_open_event_injects_selected_path_and_keeps_bound_arguments() {
        let mut args = BTreeMap::new();
        args.insert("workspace".into(), A2uiBoundValue::Literal(json!("demo")));
        let node = A2uiComponentNode {
            id: "tree".into(),
            catalog_id: "doofusdock_catalog".into(),
            component_type: "FileTree".into(),
            props: BTreeMap::from([(
                "on_open".into(),
                A2uiBoundValue::Call {
                    function: "files.open".into(),
                    args,
                },
            )]),
            children: Vec::new(),
        };

        let event = file_tree_open_event(&node, "src/main.rs").unwrap();
        assert!(
            matches!(event, A2uiWidgetEvent::InvokeCall { call_id, function, args }
            if call_id == "ui_tree_open"
                && function == "files.open"
                && args.get("workspace") == Some(&A2uiBoundValue::Literal(json!("demo")))
                && args.get("path") == Some(&A2uiBoundValue::Literal(json!("src/main.rs"))))
        );
    }

    fn sample_surface() -> A2uiSurfaceState {
        let catalog = export_doofusdock_a2ui_catalog().unwrap();
        let mut adapter = A2uiSurfaceAdapter::new(catalog, vec![]).unwrap();
        let stream = [
            json!({
                "type": "createSurface",
                "version": "1.0",
                "surface_id": "render_test",
                "title": "Render Test",
                "catalog_ids": ["basic_catalog", "doofusdock_catalog"],
                "placement": { "mode": "docked" }
            })
            .to_string(),
            json!({
                "type": "updateComponents",
                "surface_id": "render_test",
                "root_id": "root",
                "components": [
                    {
                        "id": "root",
                        "catalog_id": "basic_catalog",
                        "component_type": "Column",
                        "children": ["heading", "action_btn", "toggle_cb", "gain_slider", "fft_view", "level_view"]
                    },
                    {
                        "id": "heading",
                        "catalog_id": "basic_catalog",
                        "component_type": "Text",
                        "props": { "text": { "@path": "/title" }, "variant": "title" }
                    },
                    {
                        "id": "action_btn",
                        "catalog_id": "basic_catalog",
                        "component_type": "Button",
                        "props": {
                            "label": "Apply EQ",
                            "action": { "@call": "audio.dsp.biquad_eq", "args": { "value": { "@path": "/gain" } } }
                        }
                    },
                    {
                        "id": "toggle_cb",
                        "catalog_id": "basic_catalog",
                        "component_type": "CheckBox",
                        "props": { "checked": { "@path": "/enabled" }, "label": "Active" }
                    },
                    {
                        "id": "gain_slider",
                        "catalog_id": "basic_catalog",
                        "component_type": "Slider",
                        "props": { "value": { "@path": "/gain" }, "min": -12.0, "max": 12.0, "label": "Gain" }
                    },
                    {
                        "id": "fft_view",
                        "catalog_id": "doofusdock_catalog",
                        "component_type": "SpectrumDisplay",
                        "props": { "stream_id": "audio.fft" }
                    },
                    {
                        "id": "level_view",
                        "catalog_id": "doofusdock_catalog",
                        "component_type": "LevelMeter",
                        "props": { "stream_id": "audio.level" }
                    }
                ]
            })
            .to_string(),
            json!({
                "type": "updateDataModel",
                "surface_id": "render_test",
                "ops": [
                    { "op": "set", "path": "/title", "value": "Mixed A2UI Surface" },
                    { "op": "set", "path": "/enabled", "value": true },
                    { "op": "set", "path": "/gain", "value": 3.0 }
                ]
            })
            .to_string(),
        ]
        .join("\n");
        adapter.apply_jsonl_stream(&stream, None).unwrap();
        // Verify deleteSurface/other messages don't silently fail either.
        let _ = A2uiMessage::DeleteSurface {
            surface_id: "unused".into(),
        };
        adapter.surface("render_test").unwrap().clone()
    }

    fn run_frame(
        egui_ctx: &egui::Context,
        input: egui::RawInput,
        mut body: impl FnMut(&mut egui::Ui),
    ) {
        let mut out = egui_ctx.run_ui(input, &mut |ui: &mut egui::Ui| body(ui));
        out.textures_delta.clear();
    }

    fn markdown_surface(markdown: &str) -> A2uiSurfaceState {
        let catalog = export_doofusdock_a2ui_catalog().unwrap();
        let mut adapter = A2uiSurfaceAdapter::new(catalog, vec![]).unwrap();
        let stream = [
            json!({
                "type": "createSurface",
                "version": "1.0",
                "surface_id": "markdown_cache_test",
                "title": "Markdown cache test",
                "catalog_ids": ["basic_catalog", "doofusdock_catalog"],
                "placement": { "mode": "docked" }
            })
            .to_string(),
            json!({
                "type": "updateComponents",
                "surface_id": "markdown_cache_test",
                "root_id": "markdown",
                "components": [{
                    "id": "markdown",
                    "catalog_id": "doofusdock_catalog",
                    "component_type": "MarkdownView",
                    "props": { "markdown": markdown }
                }]
            })
            .to_string(),
        ]
        .join("\n");
        adapter.apply_jsonl_stream(&stream, None).unwrap();
        adapter.surface("markdown_cache_test").unwrap().clone()
    }

    #[cfg(not(feature = "markdown-rushdown"))]
    #[test]
    fn markdown_view_preserves_inert_raw_source_by_default() {
        let surface = markdown_surface("**literal Markdown**");
        let egui_ctx = egui::Context::default();
        let mut output = egui_ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Default::default(), vec2(800.0, 600.0))),
                ..Default::default()
            },
            |ui| {
                render_a2ui_surface(ui, &surface, None, None);
            },
        );
        output.textures_delta.clear();
        assert!(output.shapes.iter().any(|clipped| match &clipped.shape {
            egui::Shape::Text(shape) => shape.galley.job.text == "**literal Markdown**",
            _ => false,
        }));
    }

    #[cfg(feature = "markdown-rushdown")]
    #[test]
    fn markdown_view_parses_once_per_source_and_keeps_document_identity_stable() {
        let surface = markdown_surface("*italic* and **strong**");
        let egui_ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Default::default(), vec2(800.0, 600.0))),
            ..Default::default()
        };
        run_frame(&egui_ctx, input.clone(), |ui| {
            render_a2ui_surface(ui, &surface, None, None);
        });

        let cache_id = semantic_markdown_cache_id("markdown_cache_test", "markdown");
        let first = egui_ctx
            .data(|data| data.get_temp::<SemanticMarkdownCache>(cache_id))
            .expect("semantic Markdown cache expected");
        let first_document = first.document.expect("supported Markdown should parse");
        let SemanticBlock::Paragraph { content, .. } = &first_document.blocks[0] else {
            panic!("paragraph expected")
        };
        assert!(
            content
                .iter()
                .any(|inline| matches!(&inline.content, SemanticInlineKind::Emphasis { .. }))
        );
        assert!(
            content
                .iter()
                .any(|inline| matches!(&inline.content, SemanticInlineKind::Strong { .. }))
        );

        run_frame(&egui_ctx, input, |ui| {
            render_a2ui_surface(ui, &surface, None, None);
        });
        let second = egui_ctx
            .data(|data| data.get_temp::<SemanticMarkdownCache>(cache_id))
            .expect("cache should survive an unchanged frame");
        let second_document = second.document.expect("cached document expected");
        assert!(
            Arc::ptr_eq(&first_document, &second_document),
            "unchanged Markdown should reuse the parsed semantic document"
        );
    }

    #[cfg(feature = "markdown-rushdown")]
    #[test]
    fn markdown_view_falls_back_to_inert_source_when_parsing_rejects_constructs() {
        let surface = markdown_surface("<script>unsupported</script>");
        let egui_ctx = egui::Context::default();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Default::default(), vec2(800.0, 600.0))),
            ..Default::default()
        };
        run_frame(&egui_ctx, input, |ui| {
            render_a2ui_surface(ui, &surface, None, None);
        });
        let cache_id = semantic_markdown_cache_id("markdown_cache_test", "markdown");
        let cache = egui_ctx
            .data(|data| data.get_temp::<SemanticMarkdownCache>(cache_id))
            .expect("failed parse should be cached for the unchanged source");
        assert!(cache.document.is_none());
        assert!(cache.parse_error.is_some());
        assert_eq!(cache.source, "<script>unsupported</script>");
    }

    fn menu_bar_fixture(enabled: bool, surface_id: &str) -> (A2uiSurfaceAdapter, A2uiSurfaceState) {
        let catalog = export_doofusdock_a2ui_catalog().unwrap();
        let mut adapter = A2uiSurfaceAdapter::new(catalog, vec![]).unwrap();
        let stream = [
            json!({
                "type": "createSurface",
                "version": "1.0",
                "surface_id": surface_id,
                "title": "Menu bar test",
                "catalog_ids": ["basic_catalog", "doofusdock_catalog"],
                "placement": { "mode": "docked" }
            })
            .to_string(),
            json!({
                "type": "updateComponents",
                "surface_id": surface_id,
                "root_id": "menu_bar",
                "components": [
                    {
                        "id": "menu_bar",
                        "catalog_id": "doofusdock_catalog",
                        "component_type": "MenuBar",
                        "props": {
                            "enabled": enabled,
                            "accessible_name": "File menu"
                        },
                        "children": ["open", "save", "disabled", "exit"]
                    },
                    {
                        "id": "open",
                        "catalog_id": "basic_catalog",
                        "component_type": "Button",
                        "props": {
                            "label": "Open",
                            "action": {
                                "@call": "audio.dsp.biquad_eq",
                                "args": { "value": 2.0 }
                            }
                        }
                    },
                    {
                        "id": "save",
                        "catalog_id": "basic_catalog",
                        "component_type": "Button",
                        "props": {
                            "label": "Save",
                            "action": {
                                "@call": "audio.dsp.biquad_eq",
                                "args": { "value": 3.0 }
                            }
                        }
                    },
                    {
                        "id": "disabled",
                        "catalog_id": "basic_catalog",
                        "component_type": "Button",
                        "props": {
                            "label": "Disabled",
                            "disabled": true,
                            "action": {
                                "@call": "audio.dsp.biquad_eq",
                                "args": { "value": 4.0 }
                            }
                        }
                    },
                    {
                        "id": "exit",
                        "catalog_id": "basic_catalog",
                        "component_type": "Button",
                        "props": {
                            "label": "Exit",
                            "action": {
                                "@call": "audio.dsp.biquad_eq",
                                "args": { "value": 5.0 }
                            }
                        }
                    }
                ]
            })
            .to_string(),
        ]
        .join("\n");
        adapter.apply_jsonl_stream(&stream, None).unwrap();
        let surface = adapter.surface(surface_id).unwrap().clone();
        (adapter, surface)
    }

    fn render_menu_bar_and_click(
        egui_ctx: &egui::Context,
        adapter: &A2uiSurfaceAdapter,
        surface: &A2uiSurfaceState,
    ) -> (A2uiRenderReport, accesskit::TreeUpdate) {
        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(400.0, 120.0));
        let mut initial_report = A2uiRenderReport::default();
        let mut first = egui_ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                focused: true,
                ..Default::default()
            },
            |ui| {
                initial_report =
                    render_a2ui_surface_with_catalog(ui, surface, adapter.catalog(), None, None);
            },
        );
        first.textures_delta.clear();
        let update = first
            .platform_output
            .accesskit_update
            .expect("AccessKit tree update");
        let button_bounds = update
            .nodes
            .iter()
            .map(|(_, node)| node)
            .find(|node| node.role() == accesskit::Role::Button && node.label() == Some("Open"))
            .and_then(|node| node.bounds())
            .expect("menu child button bounds");
        let click_pos = egui::pos2(
            ((button_bounds.x0 + button_bounds.x1) * 0.5) as f32,
            ((button_bounds.y0 + button_bounds.y1) * 0.5) as f32,
        );
        let press = egui::RawInput {
            screen_rect: Some(screen),
            focused: true,
            events: vec![
                egui::Event::PointerMoved(click_pos),
                egui::Event::PointerButton {
                    pos: click_pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        };
        let release = egui::RawInput {
            screen_rect: Some(screen),
            focused: true,
            events: vec![
                egui::Event::PointerMoved(click_pos),
                egui::Event::PointerButton {
                    pos: click_pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        };
        run_frame(egui_ctx, press, |ui| {
            render_a2ui_surface_with_catalog(ui, surface, adapter.catalog(), None, None);
        });
        let mut report = A2uiRenderReport::default();
        run_frame(egui_ctx, release, |ui| {
            report = render_a2ui_surface_with_catalog(ui, surface, adapter.catalog(), None, None);
        });
        (report, update)
    }

    fn render_menu_bar_with_key(
        egui_ctx: &egui::Context,
        adapter: &A2uiSurfaceAdapter,
        surface: &A2uiSurfaceState,
        key: egui::Key,
    ) -> A2uiRenderReport {
        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(400.0, 120.0));
        let mut report = A2uiRenderReport::default();
        let input = egui::RawInput {
            screen_rect: Some(screen),
            focused: true,
            events: vec![
                egui::Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                },
                egui::Event::Key {
                    key,
                    physical_key: Some(key),
                    pressed: false,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        };

        run_frame(egui_ctx, input, |ui| {
            report = render_a2ui_surface_with_catalog(ui, surface, adapter.catalog(), None, None);
        });
        report
    }

    #[test]
    fn menu_bar_renders_accessible_rail_and_child_button_invokes_existing_call() {
        let egui_ctx = egui::Context::default();
        egui_ctx.enable_accesskit();
        let (adapter, surface) = menu_bar_fixture(true, "menu_bar_enabled");
        let (report, update) = render_menu_bar_and_click(&egui_ctx, &adapter, &surface);

        assert!(update.nodes.iter().any(|(_, node)| {
            node.role() == accesskit::Role::MenuBar && node.label() == Some("File menu")
        }));
        assert!(report.events.iter().any(|event| matches!(
            event,
            A2uiWidgetEvent::InvokeCall { call_id, function, args }
                if call_id == "ui_open"
                    && function == "audio.dsp.biquad_eq"
                    && args.get("value") == Some(&A2uiBoundValue::Literal(json!(2.0)))
        )));
    }

    #[test]
    fn disabled_menu_bar_suppresses_child_button_call() {
        let egui_ctx = egui::Context::default();
        egui_ctx.enable_accesskit();
        let (adapter, surface) = menu_bar_fixture(false, "menu_bar_disabled");
        let (report, update) = render_menu_bar_and_click(&egui_ctx, &adapter, &surface);

        assert!(update.nodes.iter().any(|(_, node)| {
            node.role() == accesskit::Role::MenuBar
                && node.label() == Some("File menu")
                && node.is_disabled()
        }));
        assert!(report.events.is_empty());
    }

    #[test]
    fn menu_bar_keyboard_navigation_skips_disabled_children_and_activates_focused_item() {
        let egui_ctx = egui::Context::default();
        egui_ctx.enable_accesskit();
        let (adapter, surface) = menu_bar_fixture(true, "menu_bar_keyboard_navigation");
        let _ = render_menu_bar_and_click(&egui_ctx, &adapter, &surface);

        assert!(
            render_menu_bar_with_key(&egui_ctx, &adapter, &surface, egui::Key::ArrowRight,)
                .events
                .is_empty()
        );
        assert!(
            render_menu_bar_with_key(&egui_ctx, &adapter, &surface, egui::Key::ArrowRight,)
                .events
                .is_empty()
        );
        assert!(
            render_menu_bar_with_key(&egui_ctx, &adapter, &surface, egui::Key::ArrowLeft,)
                .events
                .is_empty()
        );
        let save = render_menu_bar_with_key(&egui_ctx, &adapter, &surface, egui::Key::Enter);
        assert!(save.events.iter().any(|event| matches!(
            event,
            A2uiWidgetEvent::InvokeCall { call_id, function, args }
                if call_id == "ui_save"
                    && function == "audio.dsp.biquad_eq"
                    && args.get("value") == Some(&A2uiBoundValue::Literal(json!(3.0)))
        )));
    }

    #[test]
    fn menu_bar_home_end_and_space_activate_focused_items() {
        let egui_ctx = egui::Context::default();
        egui_ctx.enable_accesskit();
        let (adapter, surface) = menu_bar_fixture(true, "menu_bar_home_end");
        let _ = render_menu_bar_and_click(&egui_ctx, &adapter, &surface);

        assert!(
            render_menu_bar_with_key(&egui_ctx, &adapter, &surface, egui::Key::End,)
                .events
                .is_empty()
        );
        let exit = render_menu_bar_with_key(&egui_ctx, &adapter, &surface, egui::Key::Space);
        assert!(exit.events.iter().any(|event| matches!(
            event,
            A2uiWidgetEvent::InvokeCall { call_id, function, args }
                if call_id == "ui_exit"
                    && function == "audio.dsp.biquad_eq"
                    && args.get("value") == Some(&A2uiBoundValue::Literal(json!(5.0)))
        )));

        assert!(
            render_menu_bar_with_key(&egui_ctx, &adapter, &surface, egui::Key::Home,)
                .events
                .is_empty()
        );
        let open = render_menu_bar_with_key(&egui_ctx, &adapter, &surface, egui::Key::Enter);
        assert!(open.events.iter().any(|event| matches!(
            event,
            A2uiWidgetEvent::InvokeCall { call_id, function, args }
                if call_id == "ui_open"
                    && function == "audio.dsp.biquad_eq"
                    && args.get("value") == Some(&A2uiBoundValue::Literal(json!(2.0)))
        )));
    }

    #[test]
    fn mixed_a2ui_surface_renders_with_compiled_themes_and_zero_unthemed_fallbacks() {
        let surface = sample_surface();
        let mut streams = A2uiStreamData::default();
        streams.insert(
            "audio.fft",
            A2uiStreamFrame::Spectrum {
                bins_db: vec![-24.0, -12.0, -6.0, -18.0],
                peak_hold_db: vec![-18.0, -8.0, -3.0, -12.0],
            },
        );
        streams.insert(
            "audio.level",
            A2uiStreamFrame::Level {
                rms_db: -14.0,
                peak_db: -4.0,
            },
        );

        let copper_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("themes")
            .join("doofusdock-copper-deck");
        let ceramic_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("themes")
            .join("doofusdock-blind-ceramic");

        let mut copper = CompiledThemeResources::from_package_dir(&copper_dir).unwrap();
        let mut ceramic = CompiledThemeResources::from_package_dir(&ceramic_dir).unwrap();

        let egui_ctx = egui::Context::default();
        copper.coverage.begin_frame();
        let mut r1 = A2uiRenderReport::default();
        run_frame(&egui_ctx, egui::RawInput::default(), |ui| {
            r1 = render_a2ui_surface(ui, &surface, Some(&mut copper), Some(&streams));
        });
        assert_eq!(r1.rendered_nodes, 7);
        assert_eq!(r1.theme_id.as_deref(), Some("doofusdock-copper-deck"));
        let cov1 = copper.coverage.snapshot();
        assert!(cov1.unthemed_components.is_empty(), "{cov1:?}");

        // Live theme switch across same surface preserves nodes and records new theme ID.
        ceramic.coverage.begin_frame();
        let mut r2 = A2uiRenderReport::default();
        run_frame(&egui_ctx, egui::RawInput::default(), |ui| {
            r2 = render_a2ui_surface(ui, &surface, Some(&mut ceramic), Some(&streams));
        });
        assert_eq!(r2.rendered_nodes, 7);
        assert_eq!(r2.theme_id.as_deref(), Some("doofusdock-blind-ceramic"));
        assert!(ceramic.coverage.snapshot().unthemed_components.is_empty());
    }

    #[test]
    fn disabled_checkbox_is_inert_and_exposed_as_disabled_to_accesskit() {
        let egui_ctx = egui::Context::default();
        egui_ctx.enable_accesskit();
        let catalog = export_doofusdock_a2ui_catalog().unwrap();
        let mut adapter = A2uiSurfaceAdapter::new(catalog, vec![]).unwrap();
        let stream = [
            json!({
                "type": "createSurface",
                "version": "1.0",
                "surface_id": "disabled_checkbox",
                "title": "Disabled checkbox",
                "catalog_ids": ["basic_catalog"],
                "placement": { "mode": "docked" }
            })
            .to_string(),
            json!({
                "type": "updateComponents",
                "surface_id": "disabled_checkbox",
                "root_id": "checkbox_root",
                "components": [
                    {
                        "id": "checkbox_root",
                        "catalog_id": "basic_catalog",
                        "component_type": "Column",
                        "children": ["checkbox_alias", "checkbox_canonical"]
                    },
                    {
                        "id": "checkbox_alias",
                        "catalog_id": "basic_catalog",
                        "component_type": "CheckBox",
                        "props": {
                            "label": "Disabled through A2UI alias",
                            "checked": { "@path": "/enabled" },
                            "disabled": true
                        }
                    },
                    {
                        "id": "checkbox_canonical",
                        "catalog_id": "basic_catalog",
                        "component_type": "CheckBox",
                        "props": {
                            "label": "Disabled through UCM property",
                            "checked": { "@path": "/enabled" },
                            "enabled": false
                        }
                    }
                ]
            })
            .to_string(),
            json!({
                "type": "updateDataModel",
                "surface_id": "disabled_checkbox",
                "ops": [{ "op": "set", "path": "/enabled", "value": false }]
            })
            .to_string(),
        ]
        .join("\n");
        adapter.apply_jsonl_stream(&stream, None).unwrap();
        let surface = adapter.surface("disabled_checkbox").unwrap().clone();
        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(400.0, 200.0));
        let mut checkbox_rect = Rect::NOTHING;
        run_frame(
            &egui_ctx,
            egui::RawInput {
                screen_rect: Some(screen),
                focused: true,
                ..Default::default()
            },
            |ui| {
                render_a2ui_surface(ui, &surface, None, None);
                checkbox_rect = ui.min_rect();
            },
        );

        let click_pos = checkbox_rect.center();
        let press = egui::RawInput {
            screen_rect: Some(screen),
            focused: true,
            events: vec![
                egui::Event::PointerMoved(click_pos),
                egui::Event::PointerButton {
                    pos: click_pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        };
        let release = egui::RawInput {
            screen_rect: Some(screen),
            focused: true,
            events: vec![
                egui::Event::PointerMoved(click_pos),
                egui::Event::PointerButton {
                    pos: click_pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        };
        run_frame(&egui_ctx, press, |ui| {
            render_a2ui_surface(ui, &surface, None, None);
        });
        let mut report = A2uiRenderReport::default();
        let mut disabled_checkbox_count = 0;
        let mut output = egui_ctx.run_ui(release, &mut |ui: &mut egui::Ui| {
            report = render_a2ui_surface(ui, &surface, None, None);
        });
        output.textures_delta.clear();
        if let Some(update) = output.platform_output.accesskit_update {
            for (_, node) in &update.nodes {
                if node.role() == accesskit::Role::CheckBox
                    && matches!(
                        node.label(),
                        Some("Disabled through A2UI alias" | "Disabled through UCM property")
                    )
                {
                    disabled_checkbox_count += usize::from(node.is_disabled());
                }
            }
        }
        assert_eq!(
            disabled_checkbox_count, 2,
            "both protocol alias and canonical checkbox properties must expose disabled AccessKit state"
        );
        assert!(
            report.events.is_empty(),
            "disabled checkbox emitted an event: {:?}",
            report.events
        );
    }

    #[test]
    fn enabled_checkbox_click_emits_bound_data_patch() {
        let egui_ctx = egui::Context::default();
        let catalog = export_doofusdock_a2ui_catalog().unwrap();
        let mut adapter = A2uiSurfaceAdapter::new(catalog, vec![]).unwrap();
        let stream = [
            json!({
                "type": "createSurface",
                "version": "1.0",
                "surface_id": "enabled_checkbox",
                "title": "Enabled checkbox",
                "catalog_ids": ["basic_catalog"],
                "placement": { "mode": "docked" }
            })
            .to_string(),
            json!({
                "type": "updateComponents",
                "surface_id": "enabled_checkbox",
                "root_id": "checkbox",
                "components": [{
                    "id": "checkbox",
                    "catalog_id": "basic_catalog",
                    "component_type": "CheckBox",
                    "props": {
                        "label": "Enable processing",
                        "checked": { "@path": "/processing/enabled" },
                        "enabled": true
                    }
                }]
            })
            .to_string(),
            json!({
                "type": "updateDataModel",
                "surface_id": "enabled_checkbox",
                "ops": [{ "op": "set", "path": "/processing/enabled", "value": false }]
            })
            .to_string(),
        ]
        .join("\n");
        adapter.apply_jsonl_stream(&stream, None).unwrap();
        let surface = adapter.surface("enabled_checkbox").unwrap().clone();
        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(400.0, 200.0));
        let mut checkbox_rect = Rect::NOTHING;
        run_frame(
            &egui_ctx,
            egui::RawInput {
                screen_rect: Some(screen),
                focused: true,
                ..Default::default()
            },
            |ui| {
                render_a2ui_surface(ui, &surface, None, None);
                checkbox_rect = ui.min_rect();
            },
        );

        let click_pos = checkbox_rect.center();
        let press = egui::RawInput {
            screen_rect: Some(screen),
            focused: true,
            events: vec![
                egui::Event::PointerMoved(click_pos),
                egui::Event::PointerButton {
                    pos: click_pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        };
        let release = egui::RawInput {
            screen_rect: Some(screen),
            focused: true,
            events: vec![
                egui::Event::PointerMoved(click_pos),
                egui::Event::PointerButton {
                    pos: click_pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        };
        run_frame(&egui_ctx, press, |ui| {
            render_a2ui_surface(ui, &surface, None, None);
        });
        let mut report = A2uiRenderReport::default();
        run_frame(&egui_ctx, release, |ui| {
            report = render_a2ui_surface(ui, &surface, None, None);
        });

        assert_eq!(
            report.events,
            [A2uiWidgetEvent::DataPatch {
                path: "/processing/enabled".into(),
                value: Value::Bool(true),
            }]
        );
    }

    #[test]
    fn radio_group_selection_emits_bound_string_data_patch() {
        let egui_ctx = egui::Context::default();
        let catalog = export_doofusdock_a2ui_catalog().unwrap();
        let mut adapter = A2uiSurfaceAdapter::new(catalog, vec![]).unwrap();
        let stream = [
            json!({
                "type": "createSurface",
                "version": "1.0",
                "surface_id": "radio_group",
                "title": "Radio group",
                "catalog_ids": ["doofusdock_catalog"],
                "placement": { "mode": "docked" }
            })
            .to_string(),
            json!({
                "type": "updateComponents",
                "surface_id": "radio_group",
                "root_id": "quality",
                "components": [{
                    "id": "quality",
                    "catalog_id": "doofusdock_catalog",
                    "component_type": "RadioGroup",
                    "props": {
                        "label": "Quality",
                        "options": ["Balanced", "Detailed"],
                        "value": { "@path": "/render/quality" },
                        "enabled": true
                    }
                }]
            })
            .to_string(),
            json!({
                "type": "updateDataModel",
                "surface_id": "radio_group",
                "ops": [{
                    "op": "set",
                    "path": "/render/quality",
                    "value": "Balanced"
                }]
            })
            .to_string(),
        ]
        .join("\n");
        adapter.apply_jsonl_stream(&stream, None).unwrap();
        let surface = adapter.surface("radio_group").unwrap().clone();
        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(400.0, 200.0));
        let mut group_rect = Rect::NOTHING;
        run_frame(
            &egui_ctx,
            egui::RawInput {
                screen_rect: Some(screen),
                focused: true,
                ..Default::default()
            },
            |ui| {
                render_a2ui_surface(ui, &surface, None, None);
                group_rect = ui.min_rect();
            },
        );

        let click_pos = egui::pos2(group_rect.right() - 2.0, group_rect.center().y);
        let press = egui::RawInput {
            screen_rect: Some(screen),
            focused: true,
            events: vec![
                egui::Event::PointerMoved(click_pos),
                egui::Event::PointerButton {
                    pos: click_pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        };
        let release = egui::RawInput {
            screen_rect: Some(screen),
            focused: true,
            events: vec![
                egui::Event::PointerMoved(click_pos),
                egui::Event::PointerButton {
                    pos: click_pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        };
        run_frame(&egui_ctx, press, |ui| {
            render_a2ui_surface(ui, &surface, None, None);
        });
        let mut report = A2uiRenderReport::default();
        run_frame(&egui_ctx, release, |ui| {
            report = render_a2ui_surface(ui, &surface, None, None);
        });

        assert_eq!(
            report.events,
            [A2uiWidgetEvent::DataPatch {
                path: "/render/quality".into(),
                value: Value::String("Detailed".into()),
            }]
        );
    }

    #[test]
    fn button_press_emits_invoke_call_event_from_bound_action() {
        let copper_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("themes")
            .join("doofusdock-copper-deck");
        let mut copper = CompiledThemeResources::from_package_dir(&copper_dir).unwrap();
        let egui_ctx = egui::Context::default();

        let catalog = export_doofusdock_a2ui_catalog().unwrap();
        let mut adapter = A2uiSurfaceAdapter::new(catalog, vec![]).unwrap();
        let btn_stream = [
            json!({
                "type": "createSurface",
                "version": "1.0",
                "surface_id": "btn_only",
                "title": "Btn",
                "catalog_ids": ["basic_catalog"],
                "placement": { "mode": "docked" }
            })
            .to_string(),
            json!({
                "type": "updateComponents",
                "surface_id": "btn_only",
                "root_id": "btn",
                "components": [{
                    "id": "btn",
                    "catalog_id": "basic_catalog",
                    "component_type": "Button",
                    "props": {
                        "label": "Run DSP",
                        "action": { "@call": "audio.dsp.biquad_eq", "args": { "value": 2.0 } }
                    }
                }]
            })
            .to_string(),
        ]
        .join("\n");
        adapter.apply_jsonl_stream(&btn_stream, None).unwrap();
        let btn_surface = adapter.surface("btn_only").unwrap().clone();

        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(400.0, 200.0));
        let mut btn_rect = Rect::NOTHING;
        run_frame(
            &egui_ctx,
            egui::RawInput {
                screen_rect: Some(screen),
                focused: true,
                ..Default::default()
            },
            |ui| {
                render_a2ui_surface_with_catalog(
                    ui,
                    &btn_surface,
                    adapter.catalog(),
                    Some(&mut copper),
                    None,
                );
                btn_rect = ui.min_rect();
            },
        );
        let click_pos = btn_rect.center();

        let press = egui::RawInput {
            screen_rect: Some(screen),
            focused: true,
            events: vec![
                egui::Event::PointerMoved(click_pos),
                egui::Event::PointerButton {
                    pos: click_pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        };
        let release = egui::RawInput {
            screen_rect: Some(screen),
            focused: true,
            events: vec![
                egui::Event::PointerMoved(click_pos),
                egui::Event::PointerButton {
                    pos: click_pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        };

        run_frame(&egui_ctx, press, |ui| {
            render_a2ui_surface(ui, &btn_surface, Some(&mut copper), None);
        });
        let mut rep = A2uiRenderReport::default();
        run_frame(&egui_ctx, release, |ui| {
            rep = render_a2ui_surface_with_catalog(
                ui,
                &btn_surface,
                adapter.catalog(),
                Some(&mut copper),
                None,
            );
        });
        assert!(
            rep.events.iter().any(|ev| matches!(
                ev,
                A2uiWidgetEvent::InvokeCall { function, .. } if function == "audio.dsp.biquad_eq"
            )),
            "Expected InvokeCall for audio.dsp.biquad_eq, got {:?}",
            rep.events
        );
    }

    #[test]
    fn tab_alias_uses_tab_contract_and_emits_its_activation_action() {
        let copper_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("themes")
            .join("doofusdock-copper-deck");
        let mut copper = CompiledThemeResources::from_package_dir(&copper_dir).unwrap();
        let egui_ctx = egui::Context::default();

        let catalog = export_doofusdock_a2ui_catalog().unwrap();
        let mut adapter = A2uiSurfaceAdapter::new(catalog, vec![]).unwrap();
        let stream = [
            json!({
                "type": "createSurface", "version": "1.0", "surface_id": "tab_only",
                "title": "Tab", "catalog_ids": ["doofusdock_catalog"],
                "placement": { "mode": "docked" }
            })
            .to_string(),
            json!({
                "type": "updateComponents", "surface_id": "tab_only", "root_id": "tab",
                "components": [{
                    "id": "tab", "catalog_id": "doofusdock_catalog", "component_type": "Tab",
                    "props": {
                        "label": "Mixer", "selected": true,
                        "action": { "@call": "audio.dsp.biquad_eq", "args": { "value": 1.0 } }
                    }
                }]
            })
            .to_string(),
        ]
        .join("\n");
        adapter.apply_jsonl_stream(&stream, None).unwrap();
        let surface = adapter.surface("tab_only").unwrap().clone();

        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(400.0, 200.0));
        let mut tab_rect = Rect::NOTHING;
        run_frame(
            &egui_ctx,
            egui::RawInput {
                screen_rect: Some(screen),
                focused: true,
                ..Default::default()
            },
            |ui| {
                render_a2ui_surface(ui, &surface, Some(&mut copper), None);
                tab_rect = ui.min_rect();
            },
        );
        let click_pos = tab_rect.center();
        let press = egui::RawInput {
            screen_rect: Some(screen),
            focused: true,
            events: vec![
                egui::Event::PointerMoved(click_pos),
                egui::Event::PointerButton {
                    pos: click_pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        };
        let release = egui::RawInput {
            screen_rect: Some(screen),
            focused: true,
            events: vec![
                egui::Event::PointerMoved(click_pos),
                egui::Event::PointerButton {
                    pos: click_pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        };
        run_frame(&egui_ctx, press, |ui| {
            render_a2ui_surface(ui, &surface, Some(&mut copper), None);
        });
        let mut report = A2uiRenderReport::default();
        run_frame(&egui_ctx, release, |ui| {
            report = render_a2ui_surface(ui, &surface, Some(&mut copper), None);
        });
        assert!(
            report.events.iter().any(|event| matches!(
                event,
                A2uiWidgetEvent::InvokeCall { function, .. } if function == "audio.dsp.biquad_eq"
            )),
            "Tab activation did not emit its bound action: {:?}",
            report.events
        );
    }

    #[test]
    fn inline_surface_renders_with_compiled_theme_and_propagates_accessible_labels() {
        let copper_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("themes")
            .join("doofusdock-copper-deck");
        let mut copper = CompiledThemeResources::from_package_dir(&copper_dir).unwrap();
        let egui_ctx = egui::Context::default();
        egui_ctx.enable_accesskit();

        let catalog = export_doofusdock_a2ui_catalog().unwrap();
        let mut adapter = A2uiSurfaceAdapter::new(catalog, vec![]).unwrap();
        let inline_stream = [
            json!({
                "type": "createSurface",
                "version": "1.0",
                "surface_id": "inline_turn_1",
                "title": "Inline Tool Card",
                "catalog_ids": ["basic_catalog"],
                "placement": {
                    "mode": "inline",
                    "conversation_id": "conv-alpha",
                    "turn_id": "turn-7",
                    "max_height_px": 240.0
                }
            })
            .to_string(),
            json!({
                "type": "updateComponents",
                "surface_id": "inline_turn_1",
                "root_id": "root",
                "components": [
                    {
                        "id": "root",
                        "catalog_id": "basic_catalog",
                        "component_type": "Column",
                        "children": ["heading", "approve"]
                    },
                    {
                        "id": "heading",
                        "catalog_id": "basic_catalog",
                        "component_type": "Text",
                        "props": { "text": "Deploy artifact?", "variant": "title" }
                    },
                    {
                        "id": "approve",
                        "catalog_id": "basic_catalog",
                        "component_type": "Button",
                        "props": {
                            "label": "Approve",
                            "accessible_label": "Approve deployment target",
                            "action": { "@call": "agent.approve_deploy", "args": { "target": "win64" } }
                        }
                    }
                ]
            })
            .to_string(),
        ]
        .join("\n");

        let outcome = adapter.apply_jsonl_stream(&inline_stream, None).unwrap();
        assert!(outcome.operations.is_empty());
        let surface = adapter.surface("inline_turn_1").unwrap().clone();

        let mut report = A2uiRenderReport::default();
        let mut found_a11y_label = false;
        let mut first = egui_ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::pos2(0.0, 0.0),
                    vec2(520.0, 320.0),
                )),
                ..Default::default()
            },
            |ui| {
                report = render_a2ui_surface_inline(ui, &surface, Some(&mut copper), None, None);
            },
        );
        first.textures_delta.clear();
        let mut output = egui_ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(
                    egui::pos2(0.0, 0.0),
                    vec2(520.0, 320.0),
                )),
                ..Default::default()
            },
            |ui| {
                report = render_a2ui_surface_inline(ui, &surface, Some(&mut copper), None, None);
            },
        );
        output.textures_delta.clear();
        if let Some(update) = output.platform_output.accesskit_update {
            for (_id, node) in update.nodes {
                if node.label() == Some("Approve deployment target") {
                    found_a11y_label = true;
                }
            }
        }
        assert_eq!(report.rendered_nodes, 3);
        assert_eq!(report.theme_id.as_deref(), Some("doofusdock-copper-deck"));
        assert!(copper.coverage.snapshot().unthemed_components.is_empty());
        assert!(
            found_a11y_label,
            "Expected custom accessible_label in AccessKit update"
        );
    }
}
