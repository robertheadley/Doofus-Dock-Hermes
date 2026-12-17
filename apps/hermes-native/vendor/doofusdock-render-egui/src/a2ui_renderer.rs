//! Native themed A2UI v1.0 surface renderer built over `CompiledThemeResources`
//! and `themed_widgets`.
//!
//! Renders mixed `basic_catalog` and `doofusdock_catalog` node graphs inside any
//! Dock panel, floating window, or scratchpad while preserving persistent focus/ID
//! stability across `@path` reactive updates and zero unthemed widget fallbacks.

use crate::compiled_theme::CompiledThemeResources;
use crate::cuivre_widgets::{chip_filter, combobox, segmented_control, wheel_control};
#[cfg(feature = "markdown-rushdown")]
use crate::semantic_content_renderer::render_semantic_content;
use crate::themed_widgets::{
    themed_button, themed_button_with_emphasis, themed_checkbox, themed_checkbox_with_state,
    themed_dropdown, themed_level_meter, themed_radio, themed_range_slider, themed_rotary_dial,
    themed_slider, themed_statusbar, themed_surface_background, themed_switch, themed_text_input,
    themed_text_input_with_rows, themed_toolbar,
};
use doofus_ucm::{A2uiCatalog, A2uiComponentDef};
use doofusdock_core::{
    A2uiBoundValue, A2uiCallTarget, A2uiComponentNode, A2uiHostWidgetInput, A2uiPlacement,
    A2uiSurfaceState, MAX_A2UI_TREE_DEPTH, VisualEmphasis, evaluate_bound_value,
    export_doofusdock_a2ui_catalog,
};
#[cfg(feature = "markdown-rushdown")]
use doofusdock_core::{MAX_RUSHDOWN_MARKDOWN_BYTES, parse_markdown_rushdown};
use egui::{
    Align, Color32, Id, Layout, Rect, Response, Stroke, StrokeKind, Ui,
    menu::{MenuConfig, MenuState, SubMenu},
    vec2,
};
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
    RangeSlider,
    RotaryDial,
    Checkbox,
    Switch,
    Radio,
    Dropdown,
    SplitButton,
    MenuButton,
    TabContainer,
    Panel,
    Row,
    MenuBar,
    ContextMenu,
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
    Composition,
    Picker,
    SegmentedControl,
    ChipFilter,
    WheelControl,
    ComboBox,
    Extended,
}

fn a2ui_renderer_kind(ucm_id: &str) -> Option<A2uiRendererKind> {
    Some(match ucm_id {
        "ui.text" => A2uiRendererKind::Text,
        "ui.button" => A2uiRendererKind::Button,
        "ui.docking.tab" => A2uiRendererKind::Tab,
        "ui.text_input" => A2uiRendererKind::TextInput,
        "ui.slider" => A2uiRendererKind::Slider,
        "ui.range_slider" => A2uiRendererKind::RangeSlider,
        "ui.rotary_dial" => A2uiRendererKind::RotaryDial,
        "ui.checkbox" => A2uiRendererKind::Checkbox,
        "ui.switch" => A2uiRendererKind::Switch,
        "ui.radio" => A2uiRendererKind::Radio,
        "ui.dropdown" => A2uiRendererKind::Dropdown,
        "ui.split_button" => A2uiRendererKind::SplitButton,
        "ui.menu_button" => A2uiRendererKind::MenuButton,
        "ui.docking.container" => A2uiRendererKind::TabContainer,
        "ui.docking.panel" => A2uiRendererKind::Panel,
        "ui.toolbar" => A2uiRendererKind::Row,
        "ui.menu_bar" => A2uiRendererKind::MenuBar,
        "ui.context_menu" => A2uiRendererKind::ContextMenu,
        "ui.column" | "ui.docking.splitter" => A2uiRendererKind::Column,
        "ui.scroll_bar" => A2uiRendererKind::Extended,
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
        "ui.link"
        | "ui.command_link"
        | "ui.repeat_button"
        | "ui.hold_to_confirm_button"
        | "ui.two_step_confirmation"
        | "ui.button_group"
        | "ui.transport_controls"
        | "ui.context_action_strip"
        | "ui.overflow_action_menu"
        | "ui.undo_redo_controls"
        | "ui.search_input"
        | "ui.autocomplete_input"
        | "ui.one_time_code_input"
        | "ui.token_input"
        | "ui.rich_text_inline_field"
        | "ui.formula_input"
        | "ui.shortcut_recorder"
        | "ui.range_text_input"
        | "ui.multi_select_dropdown"
        | "ui.checklist_selector"
        | "ui.tag_editor"
        | "ui.discrete_slider"
        | "ui.breadcrumb"
        | "ui.navigation_rail"
        | "ui.navigation_sidebar"
        | "ui.tree_navigation"
        | "ui.accordion"
        | "ui.pagination"
        | "ui.wizard_stepper"
        | "ui.command_palette"
        | "ui.quick_switcher"
        | "ui.jump_list"
        | "ui.anchor_navigation"
        | "ui.back_forward_navigation"
        | "ui.search_results_navigator"
        | "ui.overflow_tabs"
        | "ui.docking_zone_selector" => A2uiRendererKind::Composition,
        "ui.date_picker"
        | "ui.date_range_picker"
        | "ui.time_picker"
        | "ui.date_time_picker"
        | "ui.color_picker"
        | "ui.gradient_picker"
        | "ui.font_picker"
        | "ui.icon_picker"
        | "ui.emoji_picker"
        | "ui.file_chooser"
        | "ui.directory_chooser" => A2uiRendererKind::Picker,
        "ui.segmented_control" => A2uiRendererKind::SegmentedControl,
        "ui.chip_filter" => A2uiRendererKind::ChipFilter,
        "ui.wheel_control" => A2uiRendererKind::WheelControl,
        "ui.combobox" => A2uiRendererKind::ComboBox,
        "ui.stack_layout"
        | "ui.row_layout"
        | "ui.grid_layout"
        | "ui.flow_layout"
        | "ui.masonry_layout"
        | "ui.wrap_layout"
        | "ui.constraint_layout"
        | "ui.absolute_canvas"
        | "ui.resizable_pane"
        | "ui.scrollable_region"
        | "ui.group_box"
        | "ui.card_container"
        | "ui.collapsible_panel"
        | "ui.drawer"
        | "ui.carousel"
        | "ui.window_shell"
        | "ui.floating_tool_window"
        | "ui.overlay_layer"
        | "ui.divider"
        | "ui.spacer"
        | "ui.responsive_breakpoint_container"
        | "ui.tooltip"
        | "ui.popover"
        | "ui.modal_dialog"
        | "ui.modeless_dialog"
        | "ui.confirmation_dialog"
        | "ui.alert_banner"
        | "ui.toast_notification"
        | "ui.notification_center"
        | "ui.badge"
        | "ui.status_indicator"
        | "ui.progress_bar"
        | "ui.indeterminate_progress"
        | "ui.circular_progress"
        | "ui.spinner"
        | "ui.skeleton_placeholder"
        | "ui.empty_state"
        | "ui.error_state"
        | "ui.offline_state"
        | "ui.inline_validation_message"
        | "ui.help_bubble"
        | "ui.task_progress_card"
        | "ui.cancellation_control"
        | "ui.undo_snackbar"
        | "ui.virtualized_list"
        | "ui.selectable_item_grid"
        | "ui.data_table"
        | "ui.tree_view"
        | "ui.tree_table"
        | "ui.thumbnail_gallery"
        | "ui.master_detail_view"
        | "ui.property_grid"
        | "ui.spreadsheet_grid"
        | "ui.pivot_table"
        | "ui.kanban_board"
        | "ui.gantt_editor"
        | "ui.calendar_month_view"
        | "ui.calendar_agenda"
        | "ui.schedule_planner"
        | "ui.filter_builder"
        | "ui.sort_builder"
        | "ui.column_chooser"
        | "ui.data_pagination"
        | "ui.drag_reorder_list"
        | "ui.transfer_list"
        | "ui.comparison_table"
        | "ui.address_form"
        | "ui.contact_editor"
        | "ui.contact_picker"
        | "ui.invoice_line_editor"
        | "ui.order_status_tracker"
        | "ui.cart_item_editor"
        | "ui.quantity_stepper"
        | "ui.rating_selector"
        | "ui.review_summary"
        | "ui.user_avatar"
        | "ui.avatar_group"
        | "ui.presence_indicator"
        | "ui.permission_matrix"
        | "ui.role_selector"
        | "ui.settings_form"
        | "ui.preferences_search"
        | "ui.form_validation_summary"
        | "ui.audit_log_viewer"
        | "ui.activity_feed"
        | "ui.file_transfer_queue"
        | "ui.conflict_resolution_dialog"
        | "ui.signature_pad"
        | "ui.barcode_display"
        | "ui.qr_code_display"
        | "ui.dashboard_kpi_tile"
        | "ui.line_chart"
        | "ui.area_chart"
        | "ui.bar_chart"
        | "ui.grouped_bar_chart"
        | "ui.stacked_bar_chart"
        | "ui.histogram"
        | "ui.scatter_plot"
        | "ui.bubble_chart"
        | "ui.pie_chart"
        | "ui.donut_chart"
        | "ui.radar_chart"
        | "ui.polar_chart"
        | "ui.heatmap"
        | "ui.box_plot"
        | "ui.violin_plot"
        | "ui.candlestick_chart"
        | "ui.waterfall_chart"
        | "ui.funnel_chart"
        | "ui.treemap"
        | "ui.sunburst_chart"
        | "ui.sankey_diagram"
        | "ui.network_graph"
        | "ui.chord_diagram"
        | "ui.parallel_coordinates"
        | "ui.contour_plot"
        | "ui.density_plot"
        | "ui.geographic_choropleth"
        | "ui.point_map"
        | "ui.route_map"
        | "ui.timeline_chart"
        | "ui.bullet_chart"
        | "ui.error_bar_chart"
        | "ui.vector_field_plot"
        | "ui.surface_plot"
        | "ui.peak_hold_meter"
        | "ui.vu_meter"
        | "ui.stereo_balance_control"
        | "ui.xy_pad"
        | "ui.pitch_bend_wheel"
        | "ui.modulation_wheel"
        | "ui.piano_roll"
        | "ui.step_sequencer"
        | "ui.drum_pad_grid"
        | "ui.adsr_envelope_editor"
        | "ui.multistage_envelope_editor"
        | "ui.lfo_editor"
        | "ui.wavetable_editor"
        | "ui.eq_curve_editor"
        | "ui.spectrogram"
        | "ui.modulation_matrix"
        | "ui.mixer_channel_strip"
        | "ui.mixer_console"
        | "ui.patch_bay"
        | "ui.patch_cable"
        | "ui.multitrack_audio_editor"
        | "ui.preset_browser"
        | "ui.midi_learn_indicator"
        | "ui.audio_player"
        | "ui.video_player"
        | "ui.media_transport_bar"
        | "ui.playback_scrubber"
        | "ui.buffered_seek_bar"
        | "ui.playback_queue"
        | "ui.album_artwork_display"
        | "ui.volume_control"
        | "ui.playback_speed_selector"
        | "ui.repeat_mode_selector"
        | "ui.shuffle_mode_control"
        | "ui.subtitle_selector"
        | "ui.audio_track_selector"
        | "ui.video_quality_selector"
        | "ui.picture_in_picture_overlay"
        | "ui.media_thumbnail_strip"
        | "ui.image_viewer"
        | "ui.image_zoom_navigator"
        | "ui.chapter_navigation"
        | "ui.digital_numeric_display"
        | "ui.strip_chart"
        | "ui.signal_trace"
        | "ui.logic_analyzer"
        | "ui.timing_diagram"
        | "ui.vector_crt_display"
        | "ui.polar_instrument_display"
        | "ui.compass_rose"
        | "ui.artificial_horizon"
        | "ui.altitude_tape"
        | "ui.speed_tape"
        | "ui.digital_multimeter_display"
        | "ui.scientific_calculator_keypad"
        | "ui.coordinate_readout"
        | "ui.crosshair_reticle"
        | "ui.precision_measurement_caliper"
        | "ui.tolerance_band_indicator"
        | "ui.circuit_schematic_editor"
        | "ui.waveform_generator_editor"
        | "ui.data_acquisition_channel_panel"
        | "ui.node_graph_editor"
        | "ui.node_port"
        | "ui.connection_edge"
        | "ui.layer_stack"
        | "ui.layer_visibility_control"
        | "ui.layer_blend_mode_selector"
        | "ui.transform_gizmo"
        | "ui.rotation_handle"
        | "ui.resize_handle"
        | "ui.anchor_point_editor"
        | "ui.vector_path_editor"
        | "ui.bezier_handle"
        | "ui.pen_tool_cursor"
        | "ui.crop_frame"
        | "ui.mask_editor"
        | "ui.lasso_selection"
        | "ui.marquee_selection"
        | "ui.brush_cursor"
        | "ui.brush_settings_panel"
        | "ui.ruler"
        | "ui.guide_line"
        | "ui.snap_indicator"
        | "ui.color_curves_editor"
        | "ui.gradient_stop_editor"
        | "ui.animation_timeline"
        | "ui.keyframe_editor"
        | "ui.onion_skin_overlay"
        | "ui.filmstrip"
        | "ui.scene_hierarchy"
        | "ui.camera_orbit_control"
        | "ui.material_inspector"
        | "ui.plain_text_editor"
        | "ui.code_editor"
        | "ui.rich_text_editor"
        | "ui.markdown_editor"
        | "ui.html_preview"
        | "ui.pdf_viewer"
        | "ui.paginated_document_viewer"
        | "ui.hex_editor"
        | "ui.terminal_emulator"
        | "ui.merge_conflict_editor"
        | "ui.line_number_gutter"
        | "ui.code_folding_gutter"
        | "ui.document.minimap"
        | "ui.breakpoint_gutter"
        | "ui.diagnostics_panel"
        | "ui.find_replace_panel"
        | "ui.document_outline"
        | "ui.annotation_sidebar"
        | "ui.comment_thread"
        | "ui.footnote_editor"
        | "ui.equation_editor"
        | "ui.message_bubble"
        | "ui.chat_composer"
        | "ui.streaming_response_block"
        | "ui.tool_input_output_inspector"
        | "ui.approval_request_card"
        | "ui.plan_viewer"
        | "ui.task_dependency_tree"
        | "ui.agent_roster"
        | "ui.model_selector"
        | "ui.token_usage_display"
        | "ui.context_budget_indicator"
        | "ui.citation_chip"
        | "ui.source_preview_card"
        | "ui.artifact_panel"
        | "ui.conversation_history_browser"
        | "ui.prompt_template_editor"
        | "ui.conversation_branch_navigator"
        | "ui.run_timeline"
        | "ui.evidence_inspector"
        | "ui.inline_interactive_artifact_host"
        | "ui.health_bar"
        | "ui.stamina_bar"
        | "ui.experience_bar"
        | "ui.inventory_slot"
        | "ui.inventory_grid"
        | "ui.equipment_panel"
        | "ui.hotbar"
        | "ui.radial_action_menu"
        | "ui.game.minimap_display"
        | "ui.world_map_panel"
        | "ui.quest_tracker"
        | "ui.dialogue_choice_panel"
        | "ui.cooldown_indicator"
        | "ui.damage_number_overlay"
        | "ui.reticle"
        | "ui.objective_marker"
        | "ui.skill_tree"
        | "ui.character_stats_panel"
        | "ui.scoreboard"
        | "ui.controller_button_prompt"
        | "ui.grouped_list"
        | "ui.sparkline_card"
        | "ui.meter_gauge"
        | "ui.slider_bar"
        | "ui.piano_keyboard"
        | "ui.audio.oscilloscope"
        | "ui.text.marquee"
        | "ui.clock.readout"
        | "ui.viewport_3d" => A2uiRendererKind::Extended,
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
        Some(A2uiRendererKind::RangeSlider) => render_range_slider(ui, ctx, node, widget_id),
        Some(A2uiRendererKind::RotaryDial) => render_rotary_dial(ui, ctx, node, widget_id),
        Some(A2uiRendererKind::Checkbox) => render_checkbox(ui, ctx, node),
        Some(A2uiRendererKind::Switch) => render_switch(ui, ctx, node),
        Some(A2uiRendererKind::Radio) => render_radio_group(ui, ctx, node),
        Some(A2uiRendererKind::Dropdown) => render_dropdown(ui, ctx, node, widget_id),
        Some(A2uiRendererKind::SplitButton) => render_split_button(ui, ctx, node, widget_id),
        Some(A2uiRendererKind::MenuButton) => render_menu_button(ui, ctx, node, widget_id, depth),
        Some(A2uiRendererKind::TabContainer) => render_tab_container(ui, ctx, node, depth),
        Some(A2uiRendererKind::Panel) => render_card_container(ui, ctx, node, depth),
        Some(A2uiRendererKind::Row) => render_row_container(ui, ctx, node, depth),
        Some(A2uiRendererKind::MenuBar) => render_menu_bar(ui, ctx, node, depth),
        Some(A2uiRendererKind::ContextMenu) => render_context_menu(ui, ctx, node, depth),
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
        Some(A2uiRendererKind::Composition) => render_composition(ui, ctx, node, widget_id),
        Some(A2uiRendererKind::Picker) => render_picker(ui, ctx, node, widget_id),
        Some(A2uiRendererKind::SegmentedControl) => render_segmented_control(ui, ctx, node),
        Some(A2uiRendererKind::ChipFilter) => render_chip_filter(ui, ctx, node),
        Some(A2uiRendererKind::WheelControl) => render_wheel_control(ui, ctx, node),
        Some(A2uiRendererKind::ComboBox) => render_combobox(ui, ctx, node),
        Some(A2uiRendererKind::Extended) => render_extended_widget(ui, ctx, node, widget_id, depth),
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

/// Optional finite number prop; `None` when absent, non-numeric, or non-finite.
fn prop_f64_opt(ctx: &RenderTraversalCtx<'_>, node: &A2uiComponentNode, key: &str) -> Option<f64> {
    resolved_prop(ctx, node, key)
        .as_f64()
        .filter(|v| v.is_finite())
}

/// Optional non-negative integer prop, capped at 16; `None` when absent or invalid.
fn prop_usize_opt(
    ctx: &RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    key: &str,
) -> Option<usize> {
    resolved_prop(ctx, node, key)
        .as_f64()
        .filter(|v| v.is_finite() && *v >= 0.0 && *v <= 16.0 && v.fract() == 0.0)
        .map(|v| v as usize)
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

/// Paint one menu/button item with the themed button and return its response.
///
/// Shared by plain buttons and menu items so both keep the same paint, label
/// fallback, disabled/selected handling and emphasis. Emits no action;
/// callers decide what a click or keyboard activation means for the item.
/// A submenu parent (`submenu`) paints a `▸` indicator after its label; the
/// AccessKit label stays the plain label (unless the node sets a custom
/// `accessible_label`) so a screen reader does not read the indicator glyph.
fn paint_menu_item_button(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    submenu: bool,
) -> Response {
    let plain_label = {
        let l = prop_str(ctx, node, "label");
        // `&X` declares a keyboard mnemonic; display without the marker.
        mnemonic_label(if l.is_empty() { &node.id } else { &l }).0
    };
    let label = if submenu {
        format!("{plain_label} ▸")
    } else {
        plain_label.clone()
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
    apply_accessible_label(ui, ctx, node, &resp);
    if submenu && prop_str(ctx, node, "accessible_label").trim().is_empty() {
        ui.ctx().accesskit_node_builder(resp.id, |builder| {
            builder.set_label(plain_label);
        });
    }
    resp
}

fn render_button_inner(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,

    menu_keyboard_activation: bool,
) -> Response {
    let resp = paint_menu_item_button(ui, ctx, node, false);
    let activated_by_keyboard = menu_keyboard_activation
        && resp.has_focus()
        && ui.input(|input| {
            input.key_pressed(egui::Key::Enter) || input.key_pressed(egui::Key::Space)
        });

    let mnemonic_activated = menu_keyboard_activation
        && !prop_bool(ctx, node, "disabled", false)
        && mnemonic_key_pressed(ui, mnemonic_label(&prop_str(ctx, node, "label")).1);
    if resp.clicked() || activated_by_keyboard || mnemonic_activated {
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

/// Typed text-input validation (Batch 4, DESK-01 WREF-INP-007..016).
///
/// Single rule, applied to every kind: an edit is accepted only if the
/// resulting string could still become a valid value by typing more
/// characters — it is a prefix of some valid value, or empty so the field
/// can be cleared. Anything else is rejected: the renderer emits no patch
/// and the field keeps its previous bound value. Typed input is never
/// clamped and never left flagged; only the spinbox step buttons clamp,
/// to `min`/`max`, because they are explicit actions, not typed text.
///
/// What each kind accepts (live, per keystroke):
/// - `text` (and any unknown kind): any string.
/// - `number` / `spinbox`: decimal notation (`-`, digits, at most one `.`).
/// - `decimal` / `currency`: as `number`, with at most `decimal_places`
///   fractional digits (default 2).
/// - `percent`: as `decimal`, with the value in 0–100.
/// - `unit`: a number with an optional unit suffix (`12`, `12 kg`); when
///   `unit` is set, a present suffix must be a prefix of it.
/// - `scientific`: mantissa plus an exponent (`1.5e3`); `1`, `1e`, `1e+`
///   are accepted as prefixes while typing.
/// - `phone`: only phone characters (`0-9`, `+` first, `(`, `)`, `-`, `.`,
///   space). The "at least 7 digits" completeness rule is for hosts to
///   check on submit, not enforced per keystroke.
/// - `email`: a `local@domain` prefix (one `@`, no leading dot, no `..`).
///   The "domain contains a dot" completeness rule is submit-time.
/// - `url`: no whitespace; a `://` scheme must be `http`/`https` (or a
///   prefix of one while typing). Host-dot completeness is submit-time.
///
/// `min`/`max` apply to the numeric kinds (not `scientific`): an edit is
/// accepted only if some completion of the typed prefix lies in range.
pub fn typed_text_input_accepts(
    input_type: &str,
    text: &str,
    min: Option<f64>,
    max: Option<f64>,
    decimal_places: Option<usize>,
    unit: &str,
) -> bool {
    if text.is_empty() {
        return true;
    }
    match input_type {
        "number" | "spinbox" => {
            let Some(parts) = numeric_prefix_parts(text) else {
                return false;
            };
            numeric_prefix_in_range(&parts, min, max)
        }
        "decimal" | "currency" => {
            let Some(parts) = numeric_prefix_parts(text) else {
                return false;
            };
            decimal_places_ok(&parts, decimal_places.unwrap_or(2))
                && numeric_prefix_in_range(&parts, min, max)
        }
        "percent" => {
            let Some(parts) = numeric_prefix_parts(text) else {
                return false;
            };
            let lo = Some(min.unwrap_or(0.0).max(0.0));
            let hi = Some(max.unwrap_or(100.0).min(100.0));
            decimal_places_ok(&parts, decimal_places.unwrap_or(2))
                && numeric_prefix_in_range(&parts, lo, hi)
        }
        "unit" => unit_prefix_accepts(text, min, max, unit),
        "scientific" => scientific_prefix_accepts(text),
        "phone" => text.chars().enumerate().all(|(index, ch)| {
            ch.is_ascii_digit()
                || ch == '('
                || ch == ')'
                || ch == '-'
                || ch == '.'
                || ch == ' '
                || (ch == '+' && index == 0)
        }),
        "email" => email_prefix_accepts(text),
        "url" => url_prefix_accepts(text),
        _ => true,
    }
}

/// A decimal-notation prefix: optional leading `-`, digits, at most one `.`.
struct NumericPrefixParts {
    negative: bool,
    int_digits: String,
    frac_digits: Option<String>,
}

fn numeric_prefix_parts(text: &str) -> Option<NumericPrefixParts> {
    let rest = text.strip_prefix('-').unwrap_or(text);
    let negative = rest.len() != text.len();
    let mut split = rest.split('.');
    let int_digits = split.next().unwrap_or("");
    let frac_digits = split.next().map(str::to_owned);
    if split.next().is_some() {
        return None;
    }
    if !int_digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    if let Some(frac) = &frac_digits
        && !frac.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    if int_digits.is_empty() && frac_digits.is_none() && !negative {
        return None;
    }
    Some(NumericPrefixParts {
        negative,
        int_digits: int_digits.to_owned(),
        frac_digits,
    })
}

fn decimal_places_ok(parts: &NumericPrefixParts, limit: usize) -> bool {
    parts
        .frac_digits
        .as_ref()
        .is_none_or(|frac| frac.len() <= limit)
}

fn intervals_overlap(first_lo: f64, first_hi: f64, lo: f64, hi: f64) -> bool {
    first_lo <= hi && first_hi >= lo
}

/// True when some number the typed prefix could still become lies in
/// [`min`, `max`]. Appending digits to `N` reaches `[N*10^k, (N+1)*10^k)`
/// for `k = 0, 1, ...`; appending digits after a decimal point reaches
/// `[value, value + 10^-frac_digits)`.
fn numeric_prefix_in_range(parts: &NumericPrefixParts, min: Option<f64>, max: Option<f64>) -> bool {
    if min.is_none() && max.is_none() {
        return true;
    }
    let lo = min.unwrap_or(f64::NEG_INFINITY);
    let hi = max.unwrap_or(f64::INFINITY);
    if lo > hi {
        return false;
    }
    if parts.int_digits.is_empty() {
        // `-` alone can still become any negative number; `.` / `-.` can
        // still become a number in [0, 1) / (-1, 0].
        return if parts.frac_digits.is_some() {
            if parts.negative {
                lo <= 0.0 && hi > -1.0
            } else {
                lo < 1.0 && hi >= 0.0
            }
        } else {
            lo < 0.0
        };
    }
    let magnitude: f64 = parts.int_digits.parse().unwrap_or(f64::INFINITY);
    if !magnitude.is_finite() {
        return false;
    }
    match &parts.frac_digits {
        Some(frac) => {
            let frac_value: f64 = if frac.is_empty() {
                0.0
            } else {
                format!("0.{frac}").parse().unwrap_or(0.0)
            };
            let mag = magnitude + frac_value;
            let step = 10f64.powi(-(frac.len() as i32));
            let (first_lo, first_hi) = if parts.negative {
                (-(mag + step), -mag)
            } else {
                (mag, mag + step)
            };
            intervals_overlap(first_lo, first_hi, lo, hi)
        }
        None => {
            let mut scale = 1.0f64;
            for _ in 0..13 {
                let base_lo = magnitude * scale;
                let base_hi = (magnitude + 1.0) * scale;
                if !base_lo.is_finite() || !base_hi.is_finite() {
                    return false;
                }
                let (first_lo, first_hi) = if parts.negative {
                    (-base_hi, -base_lo)
                } else {
                    (base_lo, base_hi)
                };
                if intervals_overlap(first_lo, first_hi, lo, hi) {
                    return true;
                }
                // Further scales only move the interval away from the range.
                if parts.negative {
                    if -base_lo < lo {
                        return false;
                    }
                } else if base_lo > hi {
                    return false;
                }
                scale *= 10.0;
            }
            false
        }
    }
}

fn unit_prefix_accepts(text: &str, min: Option<f64>, max: Option<f64>, unit: &str) -> bool {
    let num_end = text
        .char_indices()
        .take_while(|(index, ch)| ch.is_ascii_digit() || *ch == '.' || (*index == 0 && *ch == '-'))
        .map(|(index, ch)| index + ch.len_utf8())
        .last()
        .unwrap_or(0);
    let (num, rest) = text.split_at(num_end);
    if num.is_empty() {
        return false;
    }
    let Some(parts) = numeric_prefix_parts(num) else {
        return false;
    };
    if !numeric_prefix_in_range(&parts, min, max) {
        return false;
    }
    let rest = rest.trim_start_matches(' ');
    if rest.is_empty() {
        return true;
    }
    if !rest.bytes().all(|byte| byte.is_ascii_alphabetic()) {
        return false;
    }
    unit.is_empty() || unit.starts_with(rest)
}

fn scientific_prefix_accepts(text: &str) -> bool {
    let Some(exponent_at) = text.find(['e', 'E']) else {
        return numeric_prefix_parts(text).is_some();
    };
    let (mantissa, exponent) = text.split_at(exponent_at);
    if !mantissa.bytes().any(|byte| byte.is_ascii_digit()) {
        return false;
    }
    if numeric_prefix_parts(mantissa).is_none() {
        return false;
    }
    let exponent = exponent[1..]
        .strip_prefix(['+', '-'])
        .unwrap_or(&exponent[1..]);
    if !exponent.bytes().all(|byte| byte.is_ascii_digit()) {
        return false;
    }
    if exponent.is_empty() {
        return true;
    }
    text.parse::<f64>().is_ok_and(|value| value.is_finite())
}

fn email_prefix_accepts(text: &str) -> bool {
    if !text.bytes().all(|byte| {
        byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'%' | b'_' | b'+' | b'-' | b'@')
    }) {
        return false;
    }
    let mut split = text.split('@');
    let local = split.next().unwrap_or("");
    let domain = split.next();
    if split.next().is_some() {
        return false;
    }
    if domain.is_some_and(|domain| domain.contains('%')) {
        return false;
    }
    if local.is_empty() || local.starts_with('.') || local.contains("..") {
        return false;
    }
    match domain {
        None => true,
        Some(domain) => {
            !(domain.starts_with('.') || domain.starts_with('-') || domain.contains(".."))
        }
    }
}

fn url_prefix_accepts(text: &str) -> bool {
    if text.chars().any(char::is_whitespace) {
        return false;
    }
    if let Some(scheme_end) = text.find("://") {
        let scheme = text[..scheme_end].to_ascii_lowercase();
        return !scheme.is_empty() && ("http".starts_with(&scheme) || "https".starts_with(&scheme));
    }
    if let Some(colon_at) = text.find(':') {
        // Still typing a scheme: `http:`, `http:/`, `https://` are prefixes.
        let scheme = text[..colon_at].to_ascii_lowercase();
        if !("http".starts_with(&scheme) || "https".starts_with(&scheme)) {
            return false;
        }
        let rest = &text[colon_at + 1..];
        return rest.is_empty() || rest == "/" || rest.starts_with("//");
    }
    text.bytes().all(|byte| byte.is_ascii_graphic())
}

/// Format a stepped numeric value for the bound string: fixed places when
/// `decimal_places` is set, otherwise a plain integer when integral.
fn format_typed_number(value: f64, decimal_places: Option<usize>) -> String {
    if let Some(places) = decimal_places {
        return format!("{value:.places$}");
    }
    if value.fract() == 0.0 && value.abs() < 1e15 {
        format!("{}", value as i64)
    } else {
        format!("{value}")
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
    // `multiline` and `password` are declared on the `ui.text_input`
    // contract; both default to false, preserving single-line behaviour.
    let multiline = prop_bool(ctx, node, "multiline", false);
    let password = prop_bool(ctx, node, "password", false);
    let input_type = prop_str(ctx, node, "input_type");
    let kind = if input_type.trim().is_empty() {
        "text"
    } else {
        input_type.as_str()
    };
    let min = prop_f64_opt(ctx, node, "min");
    let max = prop_f64_opt(ctx, node, "max");
    let step = {
        let step = prop_f64(ctx, node, "step", 1.0).abs();
        if step > 0.0 { step } else { 1.0 }
    };
    let decimal_places = prop_usize_opt(ctx, node, "decimal_places");
    let unit = prop_str(ctx, node, "unit");
    // `enabled` is the canonical UCM property; retain A2UI's established
    // `disabled` spelling as a compatibility alias with disable taking priority.
    let enabled = prop_bool(ctx, node, "enabled", true) && !prop_bool(ctx, node, "disabled", false);

    let rows = prop_f64(ctx, node, "rows", 3.0).round().clamp(1.0, 40.0) as usize;
    let width = ui.available_width().clamp(120.0, 260.0);
    let mut step_delta: Option<f64> = None;
    if kind == "spinbox" {
        // The spinbox is an `input_type`, not a separate contract: the only
        // spinbox-specific chrome is the pair of step buttons beside the
        // field, reusing `themed_button`.
        let field_width = (width - 64.0).max(64.0);
        ui.horizontal(|ui| {
            let resp = themed_text_input_with_rows(
                ui,
                ctx.compiled_theme.as_deref_mut(),
                &mut text,
                hint,
                field_width,
                multiline,
                password,
                rows,
            );
            apply_accessible_label(ui, ctx, node, &resp);
            if themed_button(ui, ctx.compiled_theme.as_deref_mut(), "+", false, enabled).clicked() {
                step_delta = Some(step);
            }
            if themed_button(ui, ctx.compiled_theme.as_deref_mut(), "-", false, enabled).clicked() {
                step_delta = Some(-step);
            }
        });
    } else {
        let resp = themed_text_input_with_rows(
            ui,
            ctx.compiled_theme.as_deref_mut(),
            &mut text,
            hint,
            width,
            multiline,
            password,
            rows,
        );
        apply_accessible_label(ui, ctx, node, &resp);
    }

    // Reject invalid typed edits: no patch, keep the previous bound value.
    if text != before && !typed_text_input_accepts(kind, &text, min, max, decimal_places, &unit) {
        text = before.clone();
    }
    // Step buttons are explicit actions, so they clamp to min/max instead
    // of rejecting.
    if let Some(delta) = step_delta {
        let current = text.parse::<f64>().unwrap_or(min.unwrap_or(0.0));
        let mut next = current + delta;
        if let Some(lo) = min {
            next = next.max(lo);
        }
        if let Some(hi) = max {
            next = next.min(hi);
        }
        text = format_typed_number(next, decimal_places);
    }
    if text != before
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
    // `orientation` is declared on the `ui.slider` contract and defaults to
    // horizontal. `themed_slider` already maps drag position and thumb
    // placement by rect aspect, so the only orientation work here is sizing
    // the track tall instead of wide and stacking the label above it
    // instead of beside it. The screenshot path is untouched.
    let vertical = prop_str(ctx, node, "orientation") == "vertical";
    let size = if vertical {
        vec2(22.0, 150.0)
    } else {
        vec2(150.0, 22.0)
    };
    let mut paint_track = |ui: &mut Ui| {
        let resp = themed_slider(
            ui,
            ctx.compiled_theme.as_deref_mut(),
            widget_id.with("slider"),
            &mut norm,
            &label,
            size,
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
    };
    if vertical {
        ui.vertical(|ui| {
            ui.label(label.as_str());
            paint_track(ui);
        });
    } else {
        ui.horizontal(|ui| {
            ui.label(label.as_str());
            paint_track(ui);
        });
    }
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
    let mut indeterminate = prop_bool(ctx, node, "indeterminate", false);
    let before = checked;
    let before_indeterminate = indeterminate;
    let label = {
        let l = prop_str(ctx, node, "label");
        if l.is_empty() { node.id.clone() } else { l }
    };
    // `enabled` is the canonical UCM property; retain A2UI's established
    // `disabled` spelling as a compatibility alias with disable taking priority.
    let enabled = prop_bool(ctx, node, "enabled", true) && !prop_bool(ctx, node, "disabled", false);
    let resp = ui
        .add_enabled_ui(enabled, |ui| {
            themed_checkbox_with_state(
                ui,
                ctx.compiled_theme.as_deref_mut(),
                &mut checked,
                &mut indeterminate,
                &label,
            )
        })
        .inner;
    apply_accessible_label(ui, ctx, node, &resp);
    if resp.changed() || checked != before || indeterminate != before_indeterminate {
        if (resp.changed() || checked != before)
            && let Some(path) = prop_path(node, "checked")
        {
            ctx.events.push(A2uiWidgetEvent::DataPatch {
                path,
                value: Value::Bool(checked),
            });
        }
        if indeterminate != before_indeterminate
            && let Some(path) = prop_path(node, "indeterminate")
        {
            ctx.events.push(A2uiWidgetEvent::DataPatch {
                path,
                value: Value::Bool(indeterminate),
            });
        }
    }
}

fn render_switch(ui: &mut Ui, ctx: &mut RenderTraversalCtx<'_>, node: &A2uiComponentNode) {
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
            themed_switch(ui, ctx.compiled_theme.as_deref_mut(), &mut checked, &label)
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

fn render_range_slider(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    widget_id: Id,
) {
    let min = prop_f64(ctx, node, "min", 0.0);
    let max = prop_f64(ctx, node, "max", 1.0);
    let span = (max - min).abs().max(1e-6);
    let step = prop_f64(ctx, node, "step", 1.0);
    let discrete = prop_bool(ctx, node, "discrete", false);
    // `discrete` snaps low/high to the step grid; continuous ranges keep
    // their raw values. Snapping happens before render so the painted
    // thumbs and the emitted patches always agree.
    let snap = |norm: f32| -> f32 {
        if discrete && step > 0.0 {
            let step_norm = (step / span) as f32;
            if step_norm > 0.0 {
                return (norm / step_norm).round() * step_norm;
            }
        }
        norm
    };
    let mut low_norm =
        snap((((prop_f64(ctx, node, "low", min) - min) / span) as f32).clamp(0.0, 1.0));
    let mut high_norm =
        snap((((prop_f64(ctx, node, "high", max) - min) / span) as f32).clamp(0.0, 1.0));
    // Never let a bad data model cross the thumbs.
    if low_norm > high_norm {
        low_norm = high_norm;
    }
    let before_low = low_norm;
    let before_high = high_norm;
    let label = {
        let l = prop_str(ctx, node, "label");
        if l.is_empty() { node.id.clone() } else { l }
    };
    let orientation = prop_str(ctx, node, "orientation");
    let (track_w, track_h) = if orientation == "vertical" {
        (22.0, 150.0)
    } else {
        (150.0, 22.0)
    };
    let enabled = prop_bool(ctx, node, "enabled", true) && !prop_bool(ctx, node, "disabled", false);
    let mut render_track = |ui: &mut Ui| {
        ui.add_enabled_ui(enabled, |ui| {
            themed_range_slider(
                ui,
                ctx.compiled_theme.as_deref_mut(),
                widget_id.with("range_slider"),
                &mut low_norm,
                &mut high_norm,
                &label,
                vec2(track_w, track_h),
            )
        })
        .inner
    };
    let resp = if orientation == "vertical" {
        ui.vertical(|ui| {
            ui.label(label.as_str());
            render_track(ui)
        })
        .inner
    } else {
        ui.horizontal(|ui| {
            ui.label(label.as_str());
            render_track(ui)
        })
        .inner
    };
    // Snap the dragged thumbs too, so the emitted patch sits on the grid
    // (snapping is monotonic, so low <= high still holds).
    low_norm = snap(low_norm).clamp(0.0, 1.0);
    high_norm = snap(high_norm).clamp(0.0, 1.0);
    apply_accessible_label(ui, ctx, node, &resp);
    if resp.changed()
        || (low_norm - before_low).abs() > 1e-5
        || (high_norm - before_high).abs() > 1e-5
    {
        if (low_norm - before_low).abs() > 1e-5
            && let Some(path) = prop_path(node, "low")
        {
            let mapped = min + f64::from(low_norm) * (max - min);
            ctx.events.push(A2uiWidgetEvent::DataPatch {
                path,
                value: json!((mapped * 1000.0).round() / 1000.0),
            });
        }
        if (high_norm - before_high).abs() > 1e-5
            && let Some(path) = prop_path(node, "high")
        {
            let mapped = min + f64::from(high_norm) * (max - min);
            ctx.events.push(A2uiWidgetEvent::DataPatch {
                path,
                value: json!((mapped * 1000.0).round() / 1000.0),
            });
        }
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

/// Split button (`ui.split_button`): composition of `ui.button` + `ui.dropdown`,
/// not a new primitive. The main half is a `themed_button` invoking `action`
/// exactly like `render_button`; the arrow half is a narrow `themed_button`
/// opening an `egui::Popup` whose option buttons patch `value` exactly like
/// `render_dropdown`. The popup is built here rather than reusing
/// `themed_dropdown` because that helper sizes its popup to its trigger, and
/// the arrow trigger (~40px) would clip the option labels; the popup mechanics
/// (CloseOnClick, Escape/outside-click close, ArrowDown to open, focus restore
/// on Escape) mirror `themed_dropdown` line for line.
fn render_split_button(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    widget_id: Id,
) {
    let label = {
        let l = prop_str(ctx, node, "label");
        if l.is_empty() { node.id.clone() } else { l }
    };
    // `enabled` is the canonical UCM property; retain A2UI's established
    // `disabled` spelling as a compatibility alias with disable taking priority.
    let enabled = prop_bool(ctx, node, "enabled", true) && !prop_bool(ctx, node, "disabled", false);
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
    let accessible_name = prop_str(ctx, node, "accessible_name");
    let popup_id = widget_id.with("split_arrow_popup");
    let was_open = egui::Popup::is_id_open(ui.ctx(), popup_id);
    if !enabled && was_open {
        egui::Popup::close_id(ui.ctx(), popup_id);
    }
    let mut chosen: Option<String> = None;
    ui.horizontal(|ui| {
        ui.add_enabled_ui(enabled, |ui| {
            let main_resp = themed_button(
                ui,
                ctx.compiled_theme.as_deref_mut(),
                &label,
                false,
                enabled,
            );
            apply_accessible_label(ui, ctx, node, &main_resp);
            if !accessible_name.trim().is_empty() {
                ui.ctx().accesskit_node_builder(main_resp.id, |n| {
                    n.set_label(accessible_name.clone());
                });
            }
            if main_resp.clicked() {
                emit_action_if_present(ctx, node, "action");
            }

            let arrow_resp =
                themed_button(ui, ctx.compiled_theme.as_deref_mut(), "▾", false, enabled);
            let arrow_label = if accessible_name.trim().is_empty() {
                format!("{label} options")
            } else {
                format!("{accessible_name} options")
            };
            ui.ctx().accesskit_node_builder(arrow_resp.id, |n| {
                n.set_label(arrow_label);
            });
            // ArrowDown/ArrowUp while the arrow has focus opens the popup,
            // mirroring themed_dropdown; Escape closing is handled below.
            // (A plain click needs no explicit open: Popup::menu toggles
            // on the trigger's click state by itself, and an extra open_id
            // here would toggle it straight back closed.)
            let open_via_keyboard = enabled
                && !was_open
                && arrow_resp.has_focus()
                && ui.input(|i| {
                    i.key_pressed(egui::Key::ArrowDown) || i.key_pressed(egui::Key::ArrowUp)
                });
            if open_via_keyboard {
                egui::Popup::open_id(ui.ctx(), popup_id);
                ui.ctx().request_repaint();
            }
            let escape_pressed = was_open && ui.input(|i| i.key_pressed(egui::Key::Escape));
            let popup_frame = egui::Frame::popup(ui.style())
                .fill(ui.visuals().window_fill())
                .stroke(ui.visuals().window_stroke())
                .inner_margin(4.0);
            let popup_inner = egui::Popup::menu(&arrow_resp)
                .id(popup_id)
                .width(140.0)
                .gap(2.0)
                .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
                .frame(popup_frame)
                .show(|ui| {
                    ui.set_min_width(140.0);
                    for opt in &options {
                        if themed_button(
                            ui,
                            ctx.compiled_theme.as_deref_mut(),
                            opt,
                            opt == &current,
                            true,
                        )
                        .clicked()
                        {
                            chosen = Some(opt.clone());
                        }
                    }
                });
            if popup_inner.is_some() {
                ui.ctx().accesskit_node_builder(popup_id, |node| {
                    node.set_role(accesskit::Role::ListBox);
                });
            }
            if escape_pressed && !egui::Popup::is_id_open(ui.ctx(), popup_id) {
                arrow_resp.request_focus();
            }
        });
    });
    if let (Some(opt), Some(p)) = (chosen, path) {
        ctx.events.push(A2uiWidgetEvent::DataPatch {
            path: p,
            value: Value::String(opt),
        });
    }
}

/// Menu button (`ui.menu_button`): composition of `ui.button` + menu.
/// Items are the node's `ui.button` child nodes; a child with its own button
/// children opens a nested submenu (same `render_menu_items` path as the
/// menu bar). `&X` mnemonics in labels activate with Alt+X.
fn render_menu_button(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    widget_id: Id,
    depth: usize,
) {
    let label = {
        let l = prop_str(ctx, node, "label");
        if l.is_empty() { node.id.clone() } else { l }
    };
    // `enabled` is the canonical UCM property; retain A2UI's established
    // `disabled` spelling as a compatibility alias with disable taking priority.
    let enabled = prop_bool(ctx, node, "enabled", true) && !prop_bool(ctx, node, "disabled", false);
    let accessible_name = prop_str(ctx, node, "accessible_name");
    let children = node.children.clone();
    let popup_id = widget_id.with("menu_button_popup");
    let was_open = egui::Popup::is_id_open(ui.ctx(), popup_id);
    if !enabled && was_open {
        egui::Popup::close_id(ui.ctx(), popup_id);
    }
    ui.add_enabled_ui(enabled, |ui| {
        let trigger = themed_button(
            ui,
            ctx.compiled_theme.as_deref_mut(),
            &label,
            false,
            enabled,
        );
        apply_accessible_label(ui, ctx, node, &trigger);
        if !accessible_name.trim().is_empty() {
            ui.ctx().accesskit_node_builder(trigger.id, |n| {
                n.set_label(accessible_name.clone());
            });
        }
        // A click needs no explicit open: Popup::menu toggles on the
        // trigger's click state by itself, and an extra open_id here would
        // toggle it straight back closed.
        if !enabled {
            return;
        }
        // Escape closes the popup (egui Popup behaviour, as with
        // themed_dropdown); restore focus to the trigger afterwards.
        let escape_pressed = was_open && ui.input(|i| i.key_pressed(egui::Key::Escape));
        let popup_frame = egui::Frame::popup(ui.style())
            .fill(ui.visuals().window_fill())
            .stroke(ui.visuals().window_stroke())
            .inner_margin(4.0);
        let popup_inner = egui::Popup::menu(&trigger)
            .id(popup_id)
            .width(140.0)
            .gap(2.0)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
            .frame(popup_frame)
            .show(|ui| {
                ui.set_min_width(140.0);
                egui::ScrollArea::vertical()
                    .max_height(320.0)
                    .show(ui, |ui| {
                        ui.vertical(|ui| {
                            for child_id in &children {
                                if depth + 1 > MAX_A2UI_TREE_DEPTH
                                    || !ctx.visiting.insert(child_id.clone())
                                {
                                    continue;
                                }
                                let is_button = ctx
                                    .surface
                                    .components
                                    .get(child_id)
                                    .and_then(|child| {
                                        ctx.catalog.lookup_component(
                                            &child.catalog_id,
                                            &child.component_type,
                                        )
                                    })
                                    .is_some_and(|component| {
                                        component_renderer_kind(component)
                                            == Some(A2uiRendererKind::Button)
                                    });
                                if !is_button {
                                    ctx.visiting.remove(child_id);
                                    continue;
                                }
                                if let Some(child) = ctx.surface.components.get(child_id).cloned() {
                                    ctx.rendered_nodes += 1;
                                    let grandchildren = menu_button_children(ctx, &child);
                                    if grandchildren.is_empty() {
                                        let child_widget_id = ui.scope_id().with((
                                            "a2ui",
                                            ctx.surface.surface_id.as_str(),
                                            child.id.as_str(),
                                        ));
                                        let _ = ui.push_id(child_widget_id, |ui| {
                                            render_button_inner(ui, ctx, &child, true)
                                        });
                                    } else {
                                        render_menu_items(
                                            ui,
                                            ctx,
                                            std::slice::from_ref(child_id),
                                            depth + 2,
                                            popup_id,
                                        );
                                    }
                                }
                                ctx.visiting.remove(child_id);
                            }
                        });
                    });
            });
        if popup_inner.is_some() {
            ui.ctx().accesskit_node_builder(popup_id, |builder| {
                builder.set_role(accesskit::Role::Menu);
            });
        }
        if escape_pressed && !egui::Popup::is_id_open(ui.ctx(), popup_id) {
            trigger.request_focus();
        }
    });
}

/// Segmented pill bar (`ui.segmented_control`).
///
/// Thin A2UI adapter over the existing `cuivre_widgets::segmented_control`
/// render: no new widget implementation, no behaviour change. A selection
/// change emits a `DataPatch` on the bound `selected_index` path, matching
/// the contract's `ui.segmented_control.select` event. The contract declares
/// an `enabled` property, honoured by disabling the whole control.
fn render_segmented_control(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
) {
    let options: Vec<String> = resolved_prop(ctx, node, "options")
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let option_refs: Vec<&str> = options.iter().map(String::as_str).collect();
    let mut selected = prop_f64(ctx, node, "selected_index", 0.0).round().max(0.0) as usize;
    let path = prop_path(node, "selected_index");
    let before = selected;
    let enabled = prop_bool(ctx, node, "enabled", true) && !prop_bool(ctx, node, "disabled", false);
    let changed = ui
        .add_enabled_ui(enabled, |ui| {
            segmented_control(ui, &node.id, &option_refs, &mut selected)
        })
        .inner;
    if changed
        && selected != before
        && let Some(path) = path
    {
        ctx.events.push(A2uiWidgetEvent::DataPatch {
            path,
            value: json!(selected),
        });
    }
}

/// Multi-select filter chip strip (`ui.chip_filter`).
///
/// Thin A2UI adapter over the existing `cuivre_widgets::chip_filter` render.
/// A toggle emits a `DataPatch` carrying the full updated `active_chips`
/// array on its bound path, matching the contract's `ui.chip_filter.toggle`
/// event.
fn render_chip_filter(ui: &mut Ui, ctx: &mut RenderTraversalCtx<'_>, node: &A2uiComponentNode) {
    let chips: Vec<String> = resolved_prop(ctx, node, "chips")
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let chip_refs: Vec<&str> = chips.iter().map(String::as_str).collect();
    let mut active: BTreeSet<String> = resolved_prop(ctx, node, "active_chips")
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let path = prop_path(node, "active_chips");
    let before = active.clone();
    let changed = chip_filter(ui, &node.id, &chip_refs, &mut active);
    if changed
        && active != before
        && let Some(path) = path
    {
        ctx.events.push(A2uiWidgetEvent::DataPatch {
            path,
            value: Value::Array(
                active
                    .iter()
                    .map(|chip| Value::String(chip.clone()))
                    .collect(),
            ),
        });
    }
}

/// Pitch/mod wheel (`ui.wheel_control`).
///
/// Thin A2UI adapter over the existing `cuivre_widgets::wheel_control`
/// render. A drag (or a spring-return snap back to 0.0) emits a `DataPatch`
/// on the bound `value` path, matching the contract's
/// `ui.wheel_control.adjust` event. Values are rounded to three decimals,
/// following the existing slider/dial renderers.
fn render_wheel_control(ui: &mut Ui, ctx: &mut RenderTraversalCtx<'_>, node: &A2uiComponentNode) {
    let label = {
        let l = prop_str(ctx, node, "label");
        if l.is_empty() { node.id.clone() } else { l }
    };
    let mut value = prop_f64(ctx, node, "value", 0.0) as f32;
    let spring_return = prop_bool(ctx, node, "spring_return", false);
    let path = prop_path(node, "value");
    let before = value;
    let changed = wheel_control(ui, &node.id, &label, &mut value, spring_return);
    if changed
        && (value - before).abs() > 1e-5
        && let Some(path) = path
    {
        ctx.events.push(A2uiWidgetEvent::DataPatch {
            path,
            value: json!((f64::from(value) * 1000.0).round() / 1000.0),
        });
    }
}

/// Searchable combobox (`ui.combobox`).
///
/// Thin A2UI adapter over the existing `cuivre_widgets::combobox` render. A
/// selection change emits a `DataPatch` on the bound `value` path, matching
/// the contract's `ui.combobox.select` event; filter text typed into the
/// search field emits a `DataPatch` on the bound `filter_text` path when it
/// changes, matching the text-field renderer.
fn render_combobox(ui: &mut Ui, ctx: &mut RenderTraversalCtx<'_>, node: &A2uiComponentNode) {
    let label = {
        let l = prop_str(ctx, node, "label");
        if l.is_empty() { node.id.clone() } else { l }
    };
    let options: Vec<String> = resolved_prop(ctx, node, "options")
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default();
    let option_refs: Vec<&str> = options.iter().map(String::as_str).collect();
    let mut filter_text = prop_str(ctx, node, "filter_text");
    let filter_before = filter_text.clone();
    let filter_path = prop_path(node, "filter_text");
    let mut selected = prop_str(ctx, node, "value");
    let selected_before = selected.clone();
    let value_path = prop_path(node, "value");
    let changed = combobox(
        ui,
        &node.id,
        &label,
        &option_refs,
        &mut filter_text,
        &mut selected,
    );
    if filter_text != filter_before
        && let Some(path) = filter_path
    {
        ctx.events.push(A2uiWidgetEvent::DataPatch {
            path,
            value: Value::String(filter_text),
        });
    }
    if changed
        && selected != selected_before
        && let Some(path) = value_path
    {
        ctx.events.push(A2uiWidgetEvent::DataPatch {
            path,
            value: Value::String(selected),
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

/// The `ui.button` children of a menu node: its menu items. A menu item with
/// button children of its own is a submenu parent; anything else is skipped,
/// mirroring the menu-button rule from Batch 3.
fn menu_button_children(ctx: &RenderTraversalCtx<'_>, node: &A2uiComponentNode) -> Vec<String> {
    node.children
        .iter()
        .filter(|child_id| {
            ctx.surface
                .components
                .get(child_id.as_str())
                .is_some_and(|child| {
                    ctx.catalog
                        .lookup_component(&child.catalog_id, &child.component_type)
                        .is_some_and(|component| {
                            component_renderer_kind(component) == Some(A2uiRendererKind::Button)
                        })
                })
        })
        .cloned()
        .collect()
}

/// Per-submenu transient state that egui 0.37 keeps in the private fields of
/// `MenuState` (`focus_first`, `ignore_hover`, `arrow_focus`). Only
/// `open_item` is public there, so this batch keeps the rest here, keyed by
/// the submenu id. `focus_first` is emulated in `show_a2ui_submenu` by
/// requesting focus on the recorded first item; `arrow_focus` is emulated by
/// the focused-item records `render_menu_items` leaves behind.
#[derive(Clone, Copy, Debug, Default)]
struct A2uiSubmenuState {
    /// A keyboard-opened submenu ignores a stationary pointer until the
    /// pointer moves or a click happens (mirrors `MenuState::ignore_hover`).
    ignore_hover: bool,
    /// A submenu closed by the keyboard (Escape, ArrowLeft, or focus moving
    /// away) must not reopen on hover while the pointer sits still over its
    /// parent button — the parent menu stays open after such a close, so
    /// the hover-open heuristic would otherwise fire on the next frame.
    /// Cleared when the pointer moves or a click happens.
    suppress_hover_open: bool,
}

/// Render the items of one open menu (a menu-bar popup, a context-menu popup,
/// or a submenu) as a vertical list of buttons. Leaf items invoke their
/// action on click / Enter / Space when focused (and close the whole menu);
/// items with button children open a nested submenu through
/// [`show_a2ui_submenu`] and never invoke their own action. `depth` is the
/// tree depth of the items themselves. `menu_id` is the popup id of this
/// menu; the focused item and first item rendered here are recorded under it
/// so `show_a2ui_submenu` can move focus and detect focus leaving the menu.
fn render_menu_items(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    children: &[String],
    depth: usize,
    menu_id: Id,
) {
    let mut focused_item: Option<String> = None;
    let mut first_item: Option<Id> = None;
    let mut last_item: Option<Id> = None;
    for child_id in children {
        let Some(child) = ctx.surface.components.get(child_id).cloned() else {
            continue;
        };
        let Some(component) = ctx
            .catalog
            .lookup_component(&child.catalog_id, &child.component_type)
        else {
            continue;
        };
        if component_renderer_kind(component) != Some(A2uiRendererKind::Button) {
            continue;
        }
        if depth > MAX_A2UI_TREE_DEPTH || !ctx.visiting.insert(child_id.clone()) {
            continue;
        }
        ctx.rendered_nodes += 1;
        let widget_id =
            ui.scope_id()
                .with(("a2ui", ctx.surface.surface_id.as_str(), child.id.as_str()));
        let grandchildren = menu_button_children(ctx, &child);
        if grandchildren.is_empty() {
            let button_response =
                ui.push_id(widget_id, |ui| render_button_inner(ui, ctx, &child, true));
            let resp = &button_response.inner;
            if first_item.is_none() {
                first_item = Some(resp.id);
            }
            last_item = Some(resp.id);
            if resp.has_focus() {
                focused_item = Some(child.id.clone());
            }
            // Keyboard activation does not trip the popup's CloseOnClick, so
            // close the whole menu chain explicitly; pointer clicks close
            // through CloseOnClick already, and closing again is harmless.
            let keyboard_activated = resp.has_focus()
                && ui.input(|input| {
                    input.key_pressed(egui::Key::Enter) || input.key_pressed(egui::Key::Space)
                });
            if resp.clicked() || keyboard_activated {
                egui::Popup::close_all(ui.ctx());
            }
        } else {
            let button_response = ui.push_id(widget_id, |ui| {
                paint_menu_item_button(ui, ctx, &child, true)
            });
            let resp = &button_response.inner;
            if first_item.is_none() {
                first_item = Some(resp.id);
            }
            last_item = Some(resp.id);
            if resp.has_focus() {
                focused_item = Some(child.id.clone());
            }
            show_a2ui_submenu(ui, ctx, resp, &child.id, &grandchildren, depth + 1);
        }
        ctx.visiting.remove(child_id);
    }
    // Home/End move within this menu (egui's menu keyboard handling covers
    // arrows only); the rail keeps its own Home/End handling.
    if focused_item.is_some() {
        let target = if ui.input(|input| input.key_pressed(egui::Key::Home)) {
            first_item
        } else if ui.input(|input| input.key_pressed(egui::Key::End)) {
            last_item
        } else {
            None
        };
        if let Some(target) = target {
            ui.ctx().memory_mut(|memory| memory.request_focus(target));
        }
    }
    // Written at the end of the loop, so readers mid-render (the parent
    // button's own submenu, rendered above) see the previous frame's value.
    match focused_item {
        Some(item) => {
            ui.data_mut(|data| data.insert_temp(menu_id.with("a2ui_menu_focused_item"), item));
        }
        None => {
            ui.data_mut(|data| {
                data.remove::<String>(menu_id.with("a2ui_menu_focused_item"));
            });
        }
    }
    match first_item {
        Some(item) => {
            ui.data_mut(|data| data.insert_temp(menu_id.with("a2ui_menu_first_item"), item));
        }
        None => {
            ui.data_mut(|data| data.remove::<Id>(menu_id.with("a2ui_menu_first_item")));
        }
    }
}

/// Show a nested submenu for a menu-item button.
///
/// Adapted from egui 0.37 `egui::menu::SubMenu::show`: same open heuristics
/// (hover, click, ArrowRight, Enter/Space), same `MenuState::open_item`
/// tracking and the same popup placement (to the right of the parent item).
/// It cannot copy that function verbatim: the rest of egui's `MenuState`
/// (`focus_first`, `ignore_hover`, `arrow_focus`) is private, so those are
/// emulated here with the `A2uiSubmenuState` temp and the focused-item
/// records `render_menu_items` leaves behind. Three intentional differences
/// from stock egui, all required by the menu contract:
/// 1. Closing this submenu does NOT close its parent menu. egui propagates
///    the close with `Ui::close()`; here Escape closes one level at a time.
/// 2. When this submenu closes on Escape, the key is consumed here so the
///    ancestor popups do not also close on the same press (a probe against
///    stock egui confirmed one Escape otherwise closes the whole chain),
///    and focus returns to the parent item button.
/// 3. Arrow-key focus landing on a submenu parent does NOT auto-open it
///    (egui's `focus_first` path needs the private `MenuState` fields);
///    ArrowRight or Enter/Space opens it, then ArrowDown moves into it.
fn show_a2ui_submenu(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    button_response: &Response,
    node_id: &str,
    children: &[String],
    depth: usize,
) -> Option<egui::InnerResponse<()>> {
    // This frame is only used to measure the offset we should set for the popup, so that
    // contents align
    let measurement_frame = egui::Frame::menu(ui.style());

    let id = SubMenu::id_from_widget_id(button_response.id);

    // Get the state from the parent menu. `Popup::show` calls
    // `MenuState::mark_shown` for the popup id every frame it shows, so the
    // parent menu state never goes stale while the menu is open.
    let (open_item, menu_id, parent_config) = MenuState::from_ui(ui, |state, stack| {
        (state.open_item, stack.unique_id, MenuConfig::find(ui))
    });
    MenuState::mark_shown(ui.ctx(), menu_id);

    // The parent config comes from the popup this menu lives in, which egui
    // always tags as a plain menu (only `MenuBar::ui` marks a bar), so the
    // clone is already a non-bar config; there is no `bar` setter to call.
    let menu_config = parent_config.clone();

    // Which parent-menu item had focus when this frame started (recorded at
    // the end of the parent menu's previous render). Used below to notice
    // focus leaving this button for another parent item.
    let parent_focused_item =
        ui.data(|data| data.get_temp::<String>(menu_id.with("a2ui_menu_focused_item")));

    let menu_root_response = ui.ctx().read_response(menu_id)?;

    let hover_pos = ui.ctx().pointer_hover_pos();

    // We don't care if the user is hovering over the border
    let menu_rect = menu_root_response.rect - measurement_frame.total_margin();
    let is_hovering_menu = hover_pos.is_some_and(|pos| {
        ui.ctx().layer_id_at(pos) == Some(menu_root_response.layer_id) && menu_rect.contains(pos)
    });

    let is_any_open = open_item.is_some();
    let mut is_open = open_item == Some(id);
    let was_open = is_open;
    let mut set_open = None;

    // We expand the button rect so there is no empty space where no menu is shown
    // TODO(lucasmerlin): Instead, maybe make item_spacing.y 0.0?
    let button_rect = button_response
        .rect
        .expand2(ui.style().spacing.item_spacing / 2.0);

    // In theory some other widget could cover the button and this check would still pass
    // But since we check if no other menu is open, nothing should be able to cover the button
    let is_hovered = hover_pos.is_some_and(|pos| button_rect.contains(pos));

    // `themed_button` reports pointer clicks only, so keyboard activation
    // (Enter/Space on the focused item) is detected explicitly; egui's own
    // `Button` folds it into `clicked()`.
    let keyboard_activate = button_response.enabled()
        && button_response.has_focus()
        && ui.input(|i| i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Space));
    // `clicked` includes keyboard and accessibility click actions.
    let clicked = button_response.clicked() || keyboard_activate;
    let clicked_by_pointer = button_response.clicked_by(egui::PointerButton::Primary);
    let clicked_by_keyboard_or_access = clicked && !clicked_by_pointer;
    let focused = button_response.enabled() && button_response.has_focus();
    // `Memory::focus_direction` is private to egui; read the arrow key
    // directly (same no-modifier intent as egui's focus navigation).
    let arrow_right = focused && ui.input(|i| i.key_pressed(egui::Key::ArrowRight));
    if arrow_right {
        ui.memory_mut(|mem| mem.move_focus(egui::FocusDirection::None));
    }
    let enter = arrow_right || (focused && clicked_by_keyboard_or_access);
    let keyboard_open = enter || (!was_open && clicked_by_keyboard_or_access);
    let pointer_changed =
        ui.input(|i| i.pointer.delta() != egui::Vec2::ZERO || i.pointer.any_click());
    let mut my_state = ui
        .data(|data| data.get_temp::<A2uiSubmenuState>(id.with("a2ui_submenu_state")))
        .unwrap_or_default();
    if pointer_changed {
        my_state.suppress_hover_open = false;
    }
    if keyboard_open {
        // A keyboard-opened submenu ignores a stationary pointer until the
        // pointer moves or a click happens.
        my_state.ignore_hover = true;
    } else if !was_open || pointer_changed {
        my_state.ignore_hover = false;
    }
    let ignore_hover = my_state.ignore_hover;

    // The clicked handler is there for accessibility (keyboard navigation)
    let should_open = button_response.enabled()
        && (enter
            || (!was_open && clicked)
            || (is_hovered && !is_any_open && !my_state.suppress_hover_open));
    if should_open {
        set_open = Some(true);
        is_open = true;
        // Ensure that all other sub menus are closed when we open the menu
        MenuState::from_id(ui.ctx(), menu_id, |state| {
            state.open_item = None;
        });
    }

    // Half the margin brings the two menu frames edge-to-edge, then add the visual gap:
    let gap = measurement_frame.total_margin().sum().x * 0.5 + menu_config.submenu_gap;

    let mut response = button_response.clone();
    // Expand the button rect so that the button and the first item in the submenu are aligned
    let expand = egui::Vec2::new(0.0, measurement_frame.total_margin().sum().y * 0.5);
    response.interact_rect = response.interact_rect.expand2(expand);

    let popup_response = egui::Popup::from_response(&response)
        .id(id)
        .kind(egui::PopupKind::Menu)
        .open(is_open)
        .align(egui::RectAlign::RIGHT_START)
        .layout(Layout::top_down_justified(Align::Min))
        .gap(gap)
        .style(menu_config.style.clone())
        // The close behavior is handled by the menu (see below)
        .close_behavior(egui::PopupCloseBehavior::IgnoreClicks)
        .info(
            egui::UiStackInfo::new(egui::UiKind::Menu)
                .with_tag_value(MenuConfig::MENU_CONFIG_TAG, menu_config.clone()),
        )
        .show(|ui| {
            // Ensure our layer stays on top when the button is clicked
            if button_response.clicked() || button_response.is_pointer_button_down_on() {
                ui.ctx().move_to_top(ui.layer_id());
            }
            render_menu_items(ui, ctx, children, depth, id);
        });

    if let Some(popup_response) = &popup_response {
        ui.ctx().accesskit_node_builder(id, |node| {
            node.set_role(accesskit::Role::Menu);
        });
        // If no child sub menu is open means we must be the deepest child sub menu.
        let is_deepest_submenu = MenuState::is_deepest_open_sub_menu(ui.ctx(), id);

        // If the user clicks and the cursor is not hovering over our menu rect, it's
        // safe to assume they clicked outside the menu, so we close everything.
        // If they were to hover some other parent submenu we wouldn't be open.
        // Only edge case is the user hovering this submenu's button, so we also check
        // if we clicked outside the parent menu (which we luckily have access to here).
        let clicked_outside = is_deepest_submenu
            && popup_response.response.clicked_elsewhere()
            && menu_root_response.clicked_elsewhere();

        // We never automatically close when a submenu button is clicked, (so menus work
        // on touch devices)
        // Luckily we will always be the deepest submenu when a submenu button is clicked,
        // so the following check is enough.
        let submenu_button_clicked = button_response.clicked();

        let clicked_inside = is_deepest_submenu
            && !submenu_button_clicked
            && response.ctx.input(|i| i.pointer.any_click())
            && hover_pos.is_some_and(|pos| popup_response.response.interact_rect.contains(pos));

        let click_close = match menu_config.close_behavior {
            egui::PopupCloseBehavior::CloseOnClick => clicked_outside || clicked_inside,
            egui::PopupCloseBehavior::CloseOnClickOutside => clicked_outside,
            egui::PopupCloseBehavior::IgnoreClicks => false,
        };

        if click_close {
            set_open = Some(false);
            ui.close();
        }

        let is_moving_towards_rect = ui.input(|i| {
            i.pointer
                .is_moving_towards_rect(&popup_response.response.rect)
        });
        if is_moving_towards_rect {
            // We need to repaint while this is true, so we can detect when
            // the pointer is no longer moving towards the rect
            ui.request_repaint();
        }
        let hovering_other_menu_entry = is_open
            && !ignore_hover
            && !is_hovered
            && !popup_response.response.contains_pointer()
            && !is_moving_towards_rect
            && is_hovering_menu;

        if hovering_other_menu_entry {
            set_open = Some(false);
        }

        if ui.will_parent_close() {
            ui.data_mut(|data| data.remove_by_type::<MenuState>());
        }

        // ArrowLeft inside this submenu returns focus to the parent item and
        // closes this level (egui does this through its private
        // `arrow_focus`; here the submenu's focused-item record, written
        // during this frame's render, says whether focus is inside).
        let focus_in_submenu = ui
            .data(|data| data.get_temp::<String>(id.with("a2ui_menu_focused_item")))
            .is_some();
        if is_open && focus_in_submenu && ui.input(|i| i.key_pressed(egui::Key::ArrowLeft)) {
            set_open = Some(false);
            my_state.suppress_hover_open = true;
            ui.ctx()
                .memory_mut(|memory| memory.request_focus(button_response.id));
        }
    }

    // Keyboard-opened submenu: move focus onto its first item (egui's
    // `focus_first`), unless an Up/Down/Left key was also pressed this frame
    // — that key is navigating the parent menu instead, and the parent
    // menu's keyboard handling moves focus there.
    let nav_key_pressed = ui.input(|i| {
        i.key_pressed(egui::Key::ArrowUp)
            || i.key_pressed(egui::Key::ArrowDown)
            || i.key_pressed(egui::Key::ArrowLeft)
    });
    if keyboard_open
        && !was_open
        && !nav_key_pressed
        && let Some(first_item) =
            ui.data(|data| data.get_temp::<Id>(id.with("a2ui_menu_first_item")))
    {
        ui.ctx()
            .memory_mut(|memory| memory.request_focus(first_item));
    }

    // Focus left this button for another parent-menu item (arrow keys or
    // Tab) while the submenu was open: close this level. The parent menu's
    // focused-item record is the previous frame's value (it is written at
    // the end of the parent menu's render), and the submenu's own record is
    // this frame's, so focus having moved INTO the submenu does not count.
    let submenu_focused_item =
        ui.data(|data| data.get_temp::<String>(id.with("a2ui_menu_focused_item")));
    let focus_now = ui.memory(|memory| memory.focused());
    if was_open
        && parent_focused_item.as_deref() == Some(node_id)
        && submenu_focused_item.is_none()
        && focus_now != Some(button_response.id)
    {
        set_open = Some(false);
        my_state.suppress_hover_open = true;
    }

    // Difference from egui's `SubMenu::show`: when this submenu closes on
    // Escape, consume the key here so the ancestor popups do not close on
    // the same press, and return focus to the parent item button so keyboard
    // navigation resumes in the parent menu. (egui instead propagates the
    // close to the parent with `Ui::close()`.) Note `Popup::show` still
    // returns `Some` on the frame it closes, so the close is detected from
    // the key press itself, not from the popup response; and the popup's
    // `OpenKind::Bool` close only flips its local bool, so the menu state
    // must be cleared here or the submenu reopens next frame.
    let escape_closed = was_open && ui.input(|i| i.key_pressed(egui::Key::Escape));
    if escape_closed {
        set_open = Some(false);
        my_state.suppress_hover_open = true;
        ui.input_mut(|i| {
            i.consume_key(egui::Modifiers::NONE, egui::Key::Escape);
        });
        ui.ctx()
            .memory_mut(|memory| memory.request_focus(button_response.id));
    }

    if let Some(set_open) = set_open {
        MenuState::from_id(ui.ctx(), menu_id, |state| {
            state.open_item = set_open.then_some(id);
        });
    }
    ui.data_mut(|data| data.insert_temp(id.with("a2ui_submenu_state"), my_state));

    popup_response
}

/// Render a `ui.context_menu`: an invisible trigger area that opens the same
/// menu-item popup as the menu bar at the pointer position on right-click,
/// or at the pointer position when the trigger has focus and the context-menu
/// key is pressed. The popup contents (including nested submenus) are the
/// menu-bar's `render_menu_items`, so a cascading menu from a context menu
/// is the same mechanism, not a second menu system.
fn render_context_menu(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    depth: usize,
) {
    let enabled = prop_bool(ctx, node, "enabled", true);
    let children = menu_button_children(ctx, node);
    // The trigger fills whatever space the parent layout gives this node.
    let avail = ui.available_rect_before_wrap();
    let size = vec2(avail.width().max(40.0), avail.height().max(24.0));
    let rect = Rect::from_min_size(avail.min, size);
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let resp = ui.allocate_rect(rect, sense);
    if enabled && resp.clicked() {
        // A plain `interact` region does not take keyboard focus on its own;
        // without this the context-menu key could never reach the trigger.
        resp.request_focus();
    }
    if !enabled {
        let popup_id = resp.id.with("popup");
        if egui::Popup::is_id_open(ui.ctx(), popup_id) {
            egui::Popup::close_id(ui.ctx(), popup_id);
        }
    }
    let accessible_name = prop_str(ctx, node, "accessible_name");
    ui.ctx().accesskit_node_builder(resp.id, |builder| {
        if !accessible_name.trim().is_empty() {
            builder.set_label(accessible_name);
        }
        if !enabled {
            builder.set_disabled();
        }
    });
    if children.is_empty() {
        return;
    }
    let popup_id = resp.id.with("popup");
    // The context-menu key opens the popup at the pointer position. This
    // must go through `open_memory(Bool(true))`: `Popup::open_id` stores no
    // position, and a `PointerFixed` popup with no stored position bails
    // out of `Popup::show` entirely. The override is applied only on the
    // key frame, so the right-click path (`Popup::context_menu`'s own
    // open-memory command) is untouched on every other frame.
    let menu_key_pressed =
        enabled && resp.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Menu));
    let mut popup =
        egui::Popup::context_menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClick);
    if menu_key_pressed {
        popup = popup.open_memory(Some(egui::SetOpenCommand::Bool(true)));
    }
    let popup = popup.show(|ui| {
        render_menu_items(ui, ctx, &children, depth + 1, popup_id);
    });
    if popup.is_some() {
        ui.ctx().accesskit_node_builder(popup_id, |builder| {
            builder.set_role(accesskit::Role::Menu);
        });
    }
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
    let bar_open_menu_id = navigation_id.with("a2ui_menu_bar_open_menu");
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
                        let grandchildren = menu_button_children(ctx, &child);
                        if grandchildren.is_empty() {
                            let button_response = ui.push_id(widget_id, |ui| {
                                render_button_inner(ui, ctx, &child, true)
                            });
                            if button_response.inner.has_focus() {
                                focused_child = Some((index, button_response.inner.id));
                            }
                            if button_response.inner.clicked() || focus_request == Some(index) {
                                focus_target = Some((index, button_response.inner.id));
                            }
                        } else {
                            // A child button with button children is a submenu
                            // parent: it opens a popup menu instead of invoking
                            // its own action.
                            let button_response = ui.push_id(widget_id, |ui| {
                                paint_menu_item_button(ui, ctx, &child, false)
                            });
                            let resp = &button_response.inner;
                            if resp.has_focus() {
                                focused_child = Some((index, resp.id));
                            }
                            let mnemonic_pressed = mnemonic_key_pressed(
                                ui,
                                mnemonic_label(&prop_str(ctx, &child, "label")).1,
                            );
                            if resp.clicked() || focus_request == Some(index) || mnemonic_pressed {
                                focus_target = Some((index, resp.id));
                            }
                            if mnemonic_pressed {
                                // Clicks toggle the popup themselves; only a
                                // mnemonic needs an explicit open.
                                egui::Popup::open_id(ui.ctx(), resp.id.with("popup"));
                            }
                            let popup_id = resp.id.with("popup");
                            if enabled
                                && resp.has_focus()
                                && ui.input(|input| {
                                    input.key_pressed(egui::Key::Enter)
                                        || input.key_pressed(egui::Key::Space)
                                        || input.key_pressed(egui::Key::ArrowDown)
                                })
                            {
                                egui::Popup::open_id(ui.ctx(), popup_id);
                            }
                            // If another menu in this bar is open, hovering
                            // this button switches to its menu without a
                            // click (mirrors `egui::MenuButton::ui`).
                            let mut menu = egui::Popup::menu(resp);
                            if resp.hovered()
                                && !resp.clicked()
                                && let Some(open_menu) =
                                    ui.data(|data| data.get_temp::<Id>(bar_open_menu_id))
                                && open_menu != popup_id
                                && egui::Popup::is_id_open(ui.ctx(), open_menu)
                            {
                                menu = menu.open_memory(Some(egui::SetOpenCommand::Bool(true)));
                            }
                            let popup = menu
                                .close_behavior(egui::PopupCloseBehavior::CloseOnClick)
                                .show(|ui| {
                                    render_menu_items(ui, ctx, &grandchildren, depth + 2, popup_id);
                                });
                            if popup.is_some() {
                                ui.data_mut(|data| data.insert_temp(bar_open_menu_id, popup_id));
                                ui.ctx().accesskit_node_builder(popup_id, |builder| {
                                    builder.set_role(accesskit::Role::Menu);
                                });
                            }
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
        let value = prop_str(ctx, node, "value");
        if value.is_empty() {
            ("Unavailable".to_owned(), String::new())
        } else {
            (value, prop_str(ctx, node, "unit"))
        }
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

fn extended_archetype(id: &str) -> &'static str {
    match id {
        "ui.stack_layout" => "layout",
        "ui.row_layout" => "layout",
        "ui.grid_layout" => "layout",
        "ui.flow_layout" => "layout",
        "ui.masonry_layout" => "layout",
        "ui.wrap_layout" => "layout",
        "ui.constraint_layout" => "layout",
        "ui.absolute_canvas" => "canvas",
        "ui.resizable_pane" => "control",
        "ui.scrollable_region" => "layout",
        "ui.group_box" => "layout",
        "ui.card_container" => "display",
        "ui.collapsible_panel" => "layout",
        "ui.drawer" => "overlay",
        "ui.carousel" => "selection",
        "ui.window_shell" => "layout",
        "ui.floating_tool_window" => "overlay",
        "ui.overlay_layer" => "overlay",
        "ui.divider" => "display",
        "ui.spacer" => "display",
        "ui.responsive_breakpoint_container" => "layout",
        "ui.tooltip" => "overlay",
        "ui.popover" => "overlay",
        "ui.modal_dialog" => "overlay",
        "ui.modeless_dialog" => "overlay",
        "ui.confirmation_dialog" => "overlay",
        "ui.alert_banner" => "status",
        "ui.toast_notification" => "overlay",
        "ui.notification_center" => "overlay",
        "ui.badge" => "status",
        "ui.status_indicator" => "status",
        "ui.progress_bar" => "progress",
        "ui.indeterminate_progress" => "progress",
        "ui.circular_progress" => "progress",
        "ui.spinner" => "progress",
        "ui.skeleton_placeholder" => "display",
        "ui.empty_state" => "display",
        "ui.error_state" => "status",
        "ui.offline_state" => "status",
        "ui.inline_validation_message" => "status",
        "ui.help_bubble" => "overlay",
        "ui.task_progress_card" => "progress",
        "ui.cancellation_control" => "control",
        "ui.undo_snackbar" => "overlay",
        "ui.virtualized_list" => "list",
        "ui.selectable_item_grid" => "selection",
        "ui.data_table" => "table",
        "ui.tree_view" => "list",
        "ui.tree_table" => "table",
        "ui.thumbnail_gallery" => "selection",
        "ui.master_detail_view" => "layout",
        "ui.property_grid" => "editor",
        "ui.spreadsheet_grid" => "editor",
        "ui.pivot_table" => "table",
        "ui.kanban_board" => "list",
        "ui.gantt_editor" => "editor",
        "ui.calendar_month_view" => "selection",
        "ui.calendar_agenda" => "list",
        "ui.schedule_planner" => "editor",
        "ui.filter_builder" => "form",
        "ui.sort_builder" => "form",
        "ui.column_chooser" => "selection",
        "ui.data_pagination" => "selection",
        "ui.drag_reorder_list" => "list",
        "ui.transfer_list" => "selection",
        "ui.comparison_table" => "table",
        "ui.address_form" => "form",
        "ui.contact_editor" => "editor",
        "ui.contact_picker" => "selection",
        "ui.invoice_line_editor" => "editor",
        "ui.order_status_tracker" => "status",
        "ui.cart_item_editor" => "editor",
        "ui.quantity_stepper" => "control",
        "ui.rating_selector" => "selection",
        "ui.review_summary" => "display",
        "ui.user_avatar" => "display",
        "ui.avatar_group" => "display",
        "ui.presence_indicator" => "status",
        "ui.permission_matrix" => "editor",
        "ui.role_selector" => "selection",
        "ui.settings_form" => "form",
        "ui.preferences_search" => "form",
        "ui.form_validation_summary" => "form",
        "ui.audit_log_viewer" => "table",
        "ui.activity_feed" => "list",
        "ui.file_transfer_queue" => "progress",
        "ui.conflict_resolution_dialog" => "overlay",
        "ui.signature_pad" => "canvas",
        "ui.barcode_display" => "display",
        "ui.qr_code_display" => "display",
        "ui.dashboard_kpi_tile" => "chart",
        "ui.line_chart" => "chart",
        "ui.area_chart" => "chart",
        "ui.bar_chart" => "chart",
        "ui.grouped_bar_chart" => "chart",
        "ui.stacked_bar_chart" => "chart",
        "ui.histogram" => "chart",
        "ui.scatter_plot" => "chart",
        "ui.bubble_chart" => "chart",
        "ui.pie_chart" => "chart",
        "ui.donut_chart" => "chart",
        "ui.radar_chart" => "chart",
        "ui.polar_chart" => "chart",
        "ui.heatmap" => "chart",
        "ui.box_plot" => "chart",
        "ui.violin_plot" => "chart",
        "ui.candlestick_chart" => "chart",
        "ui.waterfall_chart" => "chart",
        "ui.funnel_chart" => "chart",
        "ui.treemap" => "chart",
        "ui.sunburst_chart" => "chart",
        "ui.sankey_diagram" => "chart",
        "ui.network_graph" => "chart",
        "ui.chord_diagram" => "chart",
        "ui.parallel_coordinates" => "chart",
        "ui.contour_plot" => "chart",
        "ui.density_plot" => "chart",
        "ui.geographic_choropleth" => "chart",
        "ui.point_map" => "chart",
        "ui.route_map" => "chart",
        "ui.timeline_chart" => "chart",
        "ui.bullet_chart" => "chart",
        "ui.error_bar_chart" => "chart",
        "ui.vector_field_plot" => "chart",
        "ui.surface_plot" => "chart",
        "ui.peak_hold_meter" => "status",
        "ui.vu_meter" => "status",
        "ui.stereo_balance_control" => "control",
        "ui.xy_pad" => "canvas",
        "ui.pitch_bend_wheel" => "control",
        "ui.modulation_wheel" => "control",
        "ui.piano_roll" => "editor",
        "ui.step_sequencer" => "editor",
        "ui.drum_pad_grid" => "control",
        "ui.adsr_envelope_editor" => "editor",
        "ui.multistage_envelope_editor" => "editor",
        "ui.lfo_editor" => "editor",
        "ui.wavetable_editor" => "editor",
        "ui.eq_curve_editor" => "editor",
        "ui.spectrogram" => "chart",
        "ui.modulation_matrix" => "table",
        "ui.mixer_channel_strip" => "control",
        "ui.mixer_console" => "layout",
        "ui.patch_bay" => "canvas",
        "ui.patch_cable" => "canvas",
        "ui.multitrack_audio_editor" => "editor",
        "ui.preset_browser" => "list",
        "ui.midi_learn_indicator" => "status",
        "ui.audio_player" => "media",
        "ui.video_player" => "media",
        "ui.media_transport_bar" => "media",
        "ui.playback_scrubber" => "control",
        "ui.buffered_seek_bar" => "progress",
        "ui.playback_queue" => "list",
        "ui.album_artwork_display" => "display",
        "ui.volume_control" => "control",
        "ui.playback_speed_selector" => "selection",
        "ui.repeat_mode_selector" => "selection",
        "ui.shuffle_mode_control" => "control",
        "ui.subtitle_selector" => "selection",
        "ui.audio_track_selector" => "selection",
        "ui.video_quality_selector" => "selection",
        "ui.picture_in_picture_overlay" => "overlay",
        "ui.media_thumbnail_strip" => "list",
        "ui.image_viewer" => "media",
        "ui.image_zoom_navigator" => "canvas",
        "ui.chapter_navigation" => "list",
        "ui.digital_numeric_display" => "display",
        "ui.strip_chart" => "chart",
        "ui.signal_trace" => "chart",
        "ui.logic_analyzer" => "chart",
        "ui.timing_diagram" => "chart",
        "ui.vector_crt_display" => "display",
        "ui.polar_instrument_display" => "display",
        "ui.compass_rose" => "display",
        "ui.artificial_horizon" => "display",
        "ui.altitude_tape" => "display",
        "ui.speed_tape" => "display",
        "ui.digital_multimeter_display" => "display",
        "ui.scientific_calculator_keypad" => "form",
        "ui.coordinate_readout" => "display",
        "ui.crosshair_reticle" => "canvas",
        "ui.precision_measurement_caliper" => "control",
        "ui.tolerance_band_indicator" => "status",
        "ui.circuit_schematic_editor" => "editor",
        "ui.waveform_generator_editor" => "editor",
        "ui.data_acquisition_channel_panel" => "layout",
        "ui.node_graph_editor" => "canvas",
        "ui.node_port" => "control",
        "ui.connection_edge" => "canvas",
        "ui.layer_stack" => "list",
        "ui.layer_visibility_control" => "control",
        "ui.layer_blend_mode_selector" => "selection",
        "ui.transform_gizmo" => "canvas",
        "ui.rotation_handle" => "control",
        "ui.resize_handle" => "control",
        "ui.anchor_point_editor" => "editor",
        "ui.vector_path_editor" => "canvas",
        "ui.bezier_handle" => "control",
        "ui.pen_tool_cursor" => "overlay",
        "ui.crop_frame" => "overlay",
        "ui.mask_editor" => "editor",
        "ui.lasso_selection" => "selection",
        "ui.marquee_selection" => "selection",
        "ui.brush_cursor" => "overlay",
        "ui.brush_settings_panel" => "form",
        "ui.ruler" => "display",
        "ui.guide_line" => "overlay",
        "ui.snap_indicator" => "status",
        "ui.color_curves_editor" => "editor",
        "ui.gradient_stop_editor" => "editor",
        "ui.animation_timeline" => "editor",
        "ui.keyframe_editor" => "editor",
        "ui.onion_skin_overlay" => "overlay",
        "ui.filmstrip" => "media",
        "ui.scene_hierarchy" => "list",
        "ui.camera_orbit_control" => "control",
        "ui.material_inspector" => "form",
        "ui.plain_text_editor" => "editor",
        "ui.code_editor" => "editor",
        "ui.rich_text_editor" => "editor",
        "ui.markdown_editor" => "editor",
        "ui.html_preview" => "document",
        "ui.pdf_viewer" => "document",
        "ui.paginated_document_viewer" => "document",
        "ui.hex_editor" => "editor",
        "ui.terminal_emulator" => "editor",
        "ui.merge_conflict_editor" => "editor",
        "ui.line_number_gutter" => "display",
        "ui.code_folding_gutter" => "control",
        "ui.document.minimap" => "display",
        "ui.breakpoint_gutter" => "control",
        "ui.diagnostics_panel" => "list",
        "ui.find_replace_panel" => "form",
        "ui.document_outline" => "list",
        "ui.annotation_sidebar" => "list",
        "ui.comment_thread" => "document",
        "ui.footnote_editor" => "editor",
        "ui.equation_editor" => "editor",
        "ui.message_bubble" => "agent",
        "ui.chat_composer" => "agent",
        "ui.streaming_response_block" => "agent",
        "ui.tool_input_output_inspector" => "agent",
        "ui.approval_request_card" => "agent",
        "ui.plan_viewer" => "agent",
        "ui.task_dependency_tree" => "agent",
        "ui.agent_roster" => "agent",
        "ui.model_selector" => "selection",
        "ui.token_usage_display" => "display",
        "ui.context_budget_indicator" => "progress",
        "ui.citation_chip" => "agent",
        "ui.source_preview_card" => "agent",
        "ui.artifact_panel" => "agent",
        "ui.conversation_history_browser" => "list",
        "ui.prompt_template_editor" => "editor",
        "ui.conversation_branch_navigator" => "agent",
        "ui.run_timeline" => "agent",
        "ui.evidence_inspector" => "agent",
        "ui.inline_interactive_artifact_host" => "agent",
        "ui.health_bar" => "progress",
        "ui.stamina_bar" => "progress",
        "ui.experience_bar" => "progress",
        "ui.inventory_slot" => "game",
        "ui.inventory_grid" => "game",
        "ui.equipment_panel" => "game",
        "ui.hotbar" => "game",
        "ui.radial_action_menu" => "overlay",
        "ui.game.minimap_display" => "game",
        "ui.world_map_panel" => "game",
        "ui.quest_tracker" => "game",
        "ui.dialogue_choice_panel" => "game",
        "ui.cooldown_indicator" => "progress",
        "ui.damage_number_overlay" => "overlay",
        "ui.reticle" => "overlay",
        "ui.objective_marker" => "overlay",
        "ui.skill_tree" => "game",
        "ui.character_stats_panel" => "game",
        "ui.scoreboard" => "table",
        "ui.controller_button_prompt" => "game",
        "ui.grouped_list" => "list",
        "ui.sparkline_card" => "display",
        "ui.meter_gauge" => "display",
        "ui.slider_bar" => "control",
        "ui.piano_keyboard" => "control",
        "ui.audio.oscilloscope" => "chart",
        "ui.text.marquee" => "display",
        "ui.clock.readout" => "display",
        "ui.viewport_3d" => "canvas",
        _ => "display",
    }
}

// ---- Extended widgets (remaining coverage families) ----------------------
// Partial widgets/compositions over primitives that exist on main. One
// shared renderer dispatching by archetype (see `extended_archetype`);
// each widget keeps its own canonical contract, constituents in
// `requires`, and declared Partial limits in ucm_discovery. Host supplies
// label/text/value/amount/options/items/rows/series state through bound
// props; interactions emit DataPatch events on the bound paths (and
// InvokeCall for an `action` call prop). No native OS, media, map, audio,
// document, or agent engine is faked here: engines and data stay host-owned,
// rendering is bounded, and nothing is persisted (storage-endurance rule).

/// Resolve numeric sparkline samples without manufacturing data for an unbound host.
fn sparkline_samples(samples: Value, data_model: &Value) -> Vec<f32> {
    samples
        .as_array()
        .into_iter()
        .flatten()
        .take(1024)
        .filter_map(|value| {
            let resolved = if value.get("@path").is_some() {
                let bound = serde_json::from_value::<A2uiBoundValue>(value.clone()).ok()?;
                evaluate_bound_value(&bound, data_model).ok()?
            } else {
                value.clone()
            };
            resolved
                .as_f64()
                .filter(|number| number.is_finite())
                .map(|number| number as f32)
        })
        .collect()
}

fn ext_series(ctx: &RenderTraversalCtx<'_>, node: &A2uiComponentNode) -> Vec<f64> {
    let mut out: Vec<f64> = resolved_prop(ctx, node, "series")
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_f64().filter(|n| n.is_finite()))
                .take(512)
                .collect()
        })
        .unwrap_or_default();
    if out.is_empty() {
        // Deterministic placeholder shape so the widget paints its form
        // before the host binds data; it is not presented as real data
        // (header/value text remains host-supplied).
        out = vec![0.2, 0.55, 0.35, 0.8, 0.5, 0.95, 0.65];
    }
    out
}

fn ext_rows(ctx: &RenderTraversalCtx<'_>, node: &A2uiComponentNode) -> Vec<Vec<String>> {
    resolved_prop(ctx, node, "rows")
        .as_array()
        .map(|arr| {
            arr.iter()
                .take(128)
                .map(|row| match row.as_array() {
                    Some(cells) => cells
                        .iter()
                        .take(16)
                        .map(|c| {
                            c.as_str()
                                .map(str::to_owned)
                                .unwrap_or_else(|| c.to_string())
                        })
                        .collect(),
                    None => vec![
                        row.as_str()
                            .map(str::to_owned)
                            .unwrap_or_else(|| row.to_string()),
                    ],
                })
                .collect()
        })
        .unwrap_or_default()
}

fn ext_norm(amount: f64, min: f64, max: f64) -> f32 {
    if (max - min).abs() < f64::EPSILON {
        return 0.0;
    }
    (((amount - min) / (max - min)) as f32).clamp(0.0, 1.0)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ExtCanvasMode {
    Line,
    Bars,
    Points,
    Pie,
    Grid,
    Radial,
    Wave,
    Map,
}

fn ext_canvas_mode(id: &str) -> ExtCanvasMode {
    let has = |needle: &str| id.contains(needle);
    if has("pie") || has("donut") || has("sunburst") || has("funnel") {
        ExtCanvasMode::Pie
    } else if has("heatmap")
        || has("treemap")
        || has("matrix")
        || has("grid")
        || has("inventory")
        || has("sequencer")
        || has("drum_pad")
        || has("piano_roll")
        || has("logic")
        || has("timing")
    {
        ExtCanvasMode::Grid
    } else if has("radar")
        || has("polar")
        || has("compass")
        || has("horizon")
        || has("reticle")
        || has("chord")
        || has("radial")
        || has("orbit")
        || has("cooldown")
    {
        ExtCanvasMode::Radial
    } else if has("bar")
        || has("histogram")
        || has("waterfall")
        || has("bullet")
        || has("box_plot")
        || has("violin")
        || has("candlestick")
        || has("error_bar")
        || has("health")
        || has("stamina")
        || has("experience")
        || has("tape")
        || has("tolerance")
    {
        ExtCanvasMode::Bars
    } else if has("scatter")
        || has("bubble")
        || has("network")
        || has("sankey")
        || has("parallel")
        || has("node")
        || has("patch")
        || has("constellation")
    {
        ExtCanvasMode::Points
    } else if has("map") || has("choropleth") || has("route") || has("minimap") {
        ExtCanvasMode::Map
    } else if has("wave")
        || has("envelope")
        || has("lfo")
        || has("wavetable")
        || has("eq_curve")
        || has("spectrogram")
        || has("trace")
        || has("strip")
        || has("oscilloscope")
        || has("spectrum")
    {
        ExtCanvasMode::Wave
    } else {
        ExtCanvasMode::Line
    }
}

/// Bounded canvas painting for chart/canvas/game/media archetypes.
/// Clicking patches `amount` (x fraction scaled to min..max) and
/// `selected_index` (segment), giving every canvas a real interaction.
fn ext_canvas(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    widget_id: Id,
    id: &str,
) {
    let series = ext_series(ctx, node);
    let mode = ext_canvas_mode(id);
    let width = ui.available_width().clamp(180.0, 420.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 140.0), egui::Sense::click_and_drag());
    let painter = ui.painter();
    let bg = ui.visuals().widgets.noninteractive.bg_fill;
    let fg = ui.visuals().text_color();
    let accent = ui.visuals().selection.bg_fill;
    painter.rect_filled(rect, 6.0, bg);
    painter.rect_stroke(
        rect,
        6.0,
        Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color),
        StrokeKind::Inside,
    );
    let inner = rect.shrink(10.0);
    let lo = series
        .iter()
        .cloned()
        .fold(f64::INFINITY, f64::min)
        .min(0.0);
    let hi = series
        .iter()
        .cloned()
        .fold(f64::NEG_INFINITY, f64::max)
        .max(lo + 1e-6);
    let norm = |v: f64| ((v - lo) / (hi - lo)) as f32;
    // Axes / gridlines.
    for i in 0..=4 {
        let y = inner.bottom() - inner.height() * (i as f32 / 4.0);
        painter.line_segment(
            [egui::pos2(inner.left(), y), egui::pos2(inner.right(), y)],
            Stroke::new(0.5, fg.gamma_multiply(0.25)),
        );
    }
    match mode {
        ExtCanvasMode::Line | ExtCanvasMode::Wave => {
            let points: Vec<egui::Pos2> = series
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    let x = inner.left()
                        + inner.width() * (i as f32 / (series.len().max(2) - 1) as f32);
                    egui::pos2(x, inner.bottom() - inner.height() * norm(*v))
                })
                .collect();
            if mode == ExtCanvasMode::Wave {
                let mid = inner.center().y;
                for p in &points {
                    painter.line_segment([egui::pos2(p.x, mid), *p], Stroke::new(1.5, accent));
                }
            }
            for pair in points.windows(2) {
                painter.line_segment([pair[0], pair[1]], Stroke::new(2.0, accent));
            }
            for p in &points {
                painter.circle_filled(*p, 2.5, fg);
            }
        }
        ExtCanvasMode::Bars => {
            let slot = inner.width() / series.len().max(1) as f32;
            for (i, v) in series.iter().enumerate() {
                let h = inner.height() * norm(*v).max(0.02);
                let bar = Rect::from_min_size(
                    egui::pos2(inner.left() + slot * i as f32 + 2.0, inner.bottom() - h),
                    vec2((slot - 4.0).max(2.0), h),
                );
                painter.rect_filled(bar, 2.0, accent);
            }
        }
        ExtCanvasMode::Points => {
            for (i, v) in series.iter().enumerate() {
                let x = inner.left() + inner.width() * ((i * 37 % 97) as f32 / 97.0);
                let y = inner.bottom() - inner.height() * norm(*v);
                painter.circle_filled(egui::pos2(x, y), 4.0, accent);
                if i > 0 {
                    let px = inner.left() + inner.width() * (((i - 1) * 37 % 97) as f32 / 97.0);
                    let py = inner.bottom() - inner.height() * norm(series[i - 1]);
                    painter.line_segment(
                        [egui::pos2(px, py), egui::pos2(x, y)],
                        Stroke::new(1.0, fg.gamma_multiply(0.5)),
                    );
                }
            }
        }
        ExtCanvasMode::Pie => {
            let center = inner.center();
            let radius = inner.height().min(inner.width()) * 0.42;
            let total: f64 = series.iter().map(|v| v.abs()).sum::<f64>().max(1e-6);
            let mut angle = -std::f32::consts::FRAC_PI_2;
            for (i, v) in series.iter().enumerate() {
                let sweep = (v.abs() / total) as f32 * std::f32::consts::TAU;
                let steps = 24;
                let mut pts = vec![center];
                for s in 0..=steps {
                    let a = angle + sweep * (s as f32 / steps as f32);
                    pts.push(center + vec2(a.cos(), a.sin()) * radius);
                }
                let shade = 0.45 + 0.5 * ((i % 5) as f32 / 4.0);
                painter.add(egui::Shape::convex_polygon(
                    pts,
                    accent.gamma_multiply(shade),
                    Stroke::new(1.0, bg),
                ));
                angle += sweep;
            }
            if id.contains("donut") || id.contains("sunburst") {
                painter.circle_filled(center, radius * 0.45, bg);
            }
        }
        ExtCanvasMode::Grid => {
            let cols = 8usize;
            let rows = series.len().div_ceil(cols).max(1);
            let cw = inner.width() / cols as f32;
            let ch = (inner.height() / rows as f32).min(28.0);
            for (i, v) in series.iter().enumerate() {
                let cell = Rect::from_min_size(
                    egui::pos2(
                        inner.left() + cw * (i % cols) as f32 + 1.0,
                        inner.top() + ch * (i / cols) as f32 + 1.0,
                    ),
                    vec2((cw - 2.0).max(2.0), (ch - 2.0).max(2.0)),
                );
                painter.rect_filled(cell, 2.0, accent.gamma_multiply(0.25 + 0.75 * norm(*v)));
            }
        }
        ExtCanvasMode::Radial => {
            let center = inner.center();
            let radius = inner.height().min(inner.width()) * 0.44;
            for ring in 1..=3 {
                painter.circle_stroke(
                    center,
                    radius * ring as f32 / 3.0,
                    Stroke::new(0.75, fg.gamma_multiply(0.35)),
                );
            }
            let points: Vec<egui::Pos2> = series
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    let a = (i as f32 / series.len().max(1) as f32) * std::f32::consts::TAU
                        - std::f32::consts::FRAC_PI_2;
                    center + vec2(a.cos(), a.sin()) * radius * norm(*v).max(0.05)
                })
                .collect();
            for pair in points.windows(2) {
                painter.line_segment([pair[0], pair[1]], Stroke::new(2.0, accent));
            }
            if points.len() > 2 {
                painter.line_segment(
                    [*points.last().unwrap(), points[0]],
                    Stroke::new(2.0, accent),
                );
            }
            painter.line_segment(
                [
                    egui::pos2(center.x - radius, center.y),
                    egui::pos2(center.x + radius, center.y),
                ],
                Stroke::new(0.75, fg.gamma_multiply(0.5)),
            );
            painter.line_segment(
                [
                    egui::pos2(center.x, center.y - radius),
                    egui::pos2(center.x, center.y + radius),
                ],
                Stroke::new(0.75, fg.gamma_multiply(0.5)),
            );
        }
        ExtCanvasMode::Map => {
            // Host-supplied points only; no tiles/geocoding are fetched.
            for i in 0..6 {
                let x = inner.left() + inner.width() * (i as f32 / 5.0);
                painter.line_segment(
                    [egui::pos2(x, inner.top()), egui::pos2(x, inner.bottom())],
                    Stroke::new(0.5, fg.gamma_multiply(0.25)),
                );
            }
            let points: Vec<egui::Pos2> = series
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    let x = inner.left()
                        + inner.width() * (i as f32 / (series.len().max(2) - 1) as f32);
                    egui::pos2(x, inner.bottom() - inner.height() * norm(*v))
                })
                .collect();
            for pair in points.windows(2) {
                painter.line_segment([pair[0], pair[1]], Stroke::new(2.5, accent));
            }
            for p in &points {
                painter.circle_filled(*p, 4.0, fg);
            }
        }
    }
    let accessible = prop_str(ctx, node, "accessible_name");
    if !accessible.trim().is_empty() {
        ui.ctx().accesskit_node_builder(resp.id, |n| {
            n.set_label(accessible.clone());
        });
    }
    if (resp.clicked() || resp.dragged())
        && let Some(ptr) = resp.interact_pointer_pos()
    {
        let frac = ((ptr.x - inner.left()) / inner.width().max(1.0)).clamp(0.0, 1.0);
        let min = prop_f64(ctx, node, "min", 0.0);
        let max = prop_f64(ctx, node, "max", 1.0);
        comp_patch(
            ctx,
            node,
            "amount",
            json!(min + f64::from(frac) * (max - min)),
        );
        let index = (frac * series.len() as f32).floor() as usize;
        comp_patch(
            ctx,
            node,
            "selected_index",
            json!(index.min(series.len().saturating_sub(1))),
        );
        emit_action_if_present(ctx, node, "action");
    }
    let _ = widget_id;
}

fn render_extended_widget(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    widget_id: Id,
    depth: usize,
) {
    let ucm_id = ctx
        .catalog
        .lookup_component(&node.catalog_id, &node.component_type)
        .map(|component| component.ucm_id.clone())
        .unwrap_or_default();
    let archetype = extended_archetype(&ucm_id);
    let enabled = comp_enabled(ctx, node);
    let options = {
        let mut o = comp_options(ctx, node, "options");
        if o.is_empty() {
            o = comp_options(ctx, node, "items");
        }
        o
    };
    let value = prop_str(ctx, node, "value");
    let text = prop_str(ctx, node, "text");
    let amount = prop_f64(ctx, node, "amount", prop_f64(ctx, node, "value", 0.0));
    let min = prop_f64(ctx, node, "min", 0.0);
    let max = prop_f64(ctx, node, "max", 1.0);
    let fallback = ucm_id
        .strip_prefix("ui.")
        .unwrap_or(&ucm_id)
        .replace(['_', '.'], " ");
    ui.add_enabled_ui(enabled, |ui| {
        ui.vertical(|ui| {
            // Existing cuivre-backed widgets keep their real renders.
            match ucm_id.as_str() {
                "ui.scroll_bar" => {
                    comp_header(ui, ctx, node, "Scroll");
                    let vertical = prop_str(ctx, node, "orientation") != "horizontal";
                    let size = if vertical {
                        vec2(18.0, 160.0)
                    } else {
                        vec2(220.0, 18.0)
                    };
                    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click_and_drag());
                    ui.painter()
                        .rect_filled(rect, 4.0, ui.visuals().extreme_bg_color);
                    let frac = ext_norm(amount, min, max);
                    let thumb_len = 0.25;
                    let thumb = if vertical {
                        Rect::from_min_size(
                            egui::pos2(
                                rect.min.x + 2.0,
                                rect.min.y + (rect.height() * (1.0 - thumb_len)) * frac,
                            ),
                            vec2(rect.width() - 4.0, rect.height() * thumb_len),
                        )
                    } else {
                        Rect::from_min_size(
                            egui::pos2(
                                rect.min.x + (rect.width() * (1.0 - thumb_len)) * frac,
                                rect.min.y + 2.0,
                            ),
                            vec2(rect.width() * thumb_len, rect.height() - 4.0),
                        )
                    };
                    ui.painter()
                        .rect_filled(thumb, 4.0, ui.visuals().selection.bg_fill);
                    ui.ctx().accesskit_node_builder(resp.id, |builder| {
                        builder.set_role(accesskit::Role::ScrollBar);
                        builder.set_label(comp_label(ctx, node, "Scroll bar"));
                        builder.set_numeric_value(amount);
                        builder.set_min_numeric_value(min);
                        builder.set_max_numeric_value(max);
                    });
                    if (resp.clicked() || resp.dragged())
                        && let Some(pos) = resp.interact_pointer_pos()
                    {
                        let f = if vertical {
                            ((pos.y - rect.min.y) / rect.height()).clamp(0.0, 1.0)
                        } else {
                            ((pos.x - rect.min.x) / rect.width()).clamp(0.0, 1.0)
                        };
                        let v = min + f64::from(f) * (max - min);
                        comp_patch(ctx, node, "value", json!(v));
                        comp_patch(ctx, node, "amount", json!(v));
                    }
                    return;
                }
                "ui.slider_bar" => {
                    comp_header(ui, ctx, node, "Fader");
                    let mut v = amount as f32;
                    let unit = prop_str(ctx, node, "unit");
                    if crate::cuivre_widgets::slider_bar(
                        ui,
                        &node.id,
                        &comp_label(ctx, node, "Level"),
                        &mut v,
                        (min as f32)..=(max as f32),
                        &unit,
                    ) {
                        comp_patch(ctx, node, "value", json!(f64::from(v)));
                    }
                    return;
                }
                "ui.meter_gauge" => {
                    comp_header(ui, ctx, node, "Gauge");
                    crate::cuivre_widgets::meter_gauge(
                        ui,
                        &comp_label(ctx, node, "Level"),
                        ext_norm(amount, min, max),
                        ext_norm(prop_f64(ctx, node, "peak_value", amount), min, max),
                        16,
                    );
                    return;
                }
                "ui.sparkline_card" => {
                    let samples = sparkline_samples(
                        resolved_prop(ctx, node, "samples"),
                        &ctx.surface.data_model,
                    );
                    crate::cuivre_widgets::sparkline_card(
                        ui,
                        &{
                            let t = prop_str(ctx, node, "title");
                            if t.is_empty() {
                                comp_label(ctx, node, "Sparkline")
                            } else {
                                t
                            }
                        },
                        &prop_str(ctx, node, "value_label"),
                        &samples,
                    );
                    if samples.len() < 2 {
                        ui.weak("Waiting for samples");
                    }
                    return;
                }
                "ui.piano_keyboard" => {
                    comp_header(ui, ctx, node, "Piano");
                    let mut active: BTreeSet<u8> = resolved_prop(ctx, node, "active_notes")
                        .as_array()
                        .map(|a| {
                            a.iter()
                                .filter_map(|v| v.as_u64().and_then(|n| u8::try_from(n).ok()))
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default()
                        .into_iter()
                        .collect();
                    if let Some(note) = crate::cuivre_widgets::piano_keyboard(
                        ui,
                        &node.id,
                        prop_f64(ctx, node, "start_midi", 60.0) as u8,
                        prop_f64(ctx, node, "octaves", 2.0) as u8,
                        &mut active,
                    ) {
                        let _ = note;
                        comp_patch(
                            ctx,
                            node,
                            "active_notes",
                            Value::Array(active.iter().map(|n| json!(u64::from(*n))).collect()),
                        );
                    }
                    return;
                }
                "ui.grouped_list" => {
                    comp_header(ui, ctx, node, "Grouped list");
                    // Items are "Group/Item" paths, as in tree navigation.
                    let options = if options.is_empty() {
                        comp_options(ctx, node, "groups")
                    } else {
                        options.clone()
                    };
                    let mut groups: Vec<(String, Vec<String>)> = Vec::new();
                    for item in &options {
                        let (group, leaf) = match item.split_once('/') {
                            Some((g, l)) => (g.to_owned(), l.to_owned()),
                            None => ("Items".to_owned(), item.clone()),
                        };
                        if let Some((_, items)) = groups.iter_mut().find(|(g, _)| *g == group) {
                            items.push(leaf);
                        } else {
                            groups.push((group, vec![leaf]));
                        }
                    }
                    let group_refs: Vec<(&str, Vec<&str>)> = groups
                        .iter()
                        .map(|(g, items)| (g.as_str(), items.iter().map(String::as_str).collect()))
                        .collect();
                    let group_slices: Vec<(&str, &[&str])> = group_refs
                        .iter()
                        .map(|(g, items)| (*g, items.as_slice()))
                        .collect();
                    let mut selected = if prop_str(ctx, node, "selected_item").is_empty() {
                        None
                    } else {
                        Some(prop_str(ctx, node, "selected_item"))
                    };
                    if crate::cuivre_widgets::grouped_list(
                        ui,
                        &node.id,
                        &group_slices,
                        &mut selected,
                    ) && let Some(sel) = selected
                    {
                        comp_patch(ctx, node, "selected_item", Value::String(sel));
                    }
                    return;
                }
                _ => {}
            }

            match archetype {
                "layout" => {
                    comp_header(ui, ctx, node, &fallback);
                    if ucm_id.contains("divider") {
                        ui.separator();
                        return;
                    }
                    if ucm_id.contains("spacer") {
                        ui.add_space((amount as f32).clamp(0.0, 256.0).max(8.0));
                        return;
                    }
                    let children = node.children.clone();
                    if children.is_empty() {
                        if options.is_empty() {
                            ui.label(
                                egui::RichText::new(if text.is_empty() {
                                    "Host supplies child components".to_owned()
                                } else {
                                    text.clone()
                                })
                                .small(),
                            );
                        } else {
                            comp_select(ui, ctx, node, &options, true, None);
                        }
                        return;
                    }
                    if ucm_id.contains("row")
                        || ucm_id.contains("flow")
                        || ucm_id.contains("wrap")
                        || ucm_id.contains("carousel")
                        || ucm_id.contains("hotbar")
                    {
                        ui.horizontal_wrapped(|ui| {
                            for child_id in children {
                                render_node(ui, ctx, &child_id, depth + 1);
                            }
                        });
                    } else if ucm_id.contains("grid") || ucm_id.contains("masonry") {
                        egui::Grid::new(widget_id.with("ext-grid"))
                            .num_columns(3)
                            .show(ui, |ui| {
                                for (i, child_id) in children.into_iter().enumerate() {
                                    render_node(ui, ctx, &child_id, depth + 1);
                                    if i % 3 == 2 {
                                        ui.end_row();
                                    }
                                }
                            });
                    } else if ucm_id.contains("collapsible") || ucm_id.contains("drawer") {
                        let open = prop_bool(ctx, node, "open", true);
                        if comp_button(
                            ui,
                            ctx,
                            node,
                            if open { "▾ Collapse" } else { "▸ Expand" },
                            open,
                        )
                        .clicked()
                        {
                            comp_patch(ctx, node, "open", Value::Bool(!open));
                        }
                        if open {
                            for child_id in children {
                                render_node(ui, ctx, &child_id, depth + 1);
                            }
                        }
                    } else {
                        // Stack/column/docking/panel/window/overlay/responsive:
                        // children in order inside a frame; host owns the
                        // real docking/window geometry (declared Partial).
                        egui::Frame::group(ui.style()).show(ui, |ui| {
                            ui.vertical(|ui| {
                                for child_id in children {
                                    render_node(ui, ctx, &child_id, depth + 1);
                                }
                            });
                        });
                    }
                }
                "overlay" => {
                    comp_header(ui, ctx, node, &fallback);
                    let open = prop_bool(ctx, node, "open", true);
                    if !open {
                        if comp_button(ui, ctx, node, "Open", false).clicked() {
                            comp_patch(ctx, node, "open", Value::Bool(true));
                        }
                        return;
                    }
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.vertical(|ui| {
                            if !text.is_empty() {
                                ui.label(&text);
                            } else if !value.is_empty() {
                                ui.label(&value);
                            }
                            if !options.is_empty() {
                                comp_select(ui, ctx, node, &options, true, None);
                            }
                            ui.horizontal(|ui| {
                                if comp_button(ui, ctx, node, "Confirm", true).clicked() {
                                    comp_patch(ctx, node, "open", Value::Bool(false));
                                    emit_action_if_present(ctx, node, "action");
                                }
                                if comp_button(ui, ctx, node, "Close", false).clicked() {
                                    comp_patch(ctx, node, "open", Value::Bool(false));
                                }
                            });
                        });
                    });
                }
                "progress" => {
                    comp_header(ui, ctx, node, &fallback);
                    let frac = ext_norm(amount, min, max);
                    if ucm_id.contains("spinner") || ucm_id.contains("indeterminate") {
                        ui.add(egui::Spinner::new());
                    } else if ucm_id.contains("circular") || ucm_id.contains("cooldown") {
                        ext_canvas(ui, ctx, node, widget_id, "ui.cooldown_indicator");
                    } else if ucm_id.contains("skeleton") {
                        for _ in 0..3 {
                            let (rect, _) = ui.allocate_exact_size(
                                vec2(ui.available_width().clamp(120.0, 320.0), 14.0),
                                egui::Sense::hover(),
                            );
                            ui.painter().rect_filled(
                                rect,
                                4.0,
                                ui.visuals().widgets.noninteractive.bg_fill,
                            );
                        }
                    } else {
                        ui.add(
                            egui::ProgressBar::new(frac)
                                .desired_width(ui.available_width().clamp(140.0, 340.0))
                                .text(format!("{:.0}%", frac * 100.0)),
                        );
                    }
                    if (ucm_id.contains("cancellation") || ucm_id.contains("task"))
                        && comp_button(ui, ctx, node, "Cancel", false).clicked()
                    {
                        comp_patch(ctx, node, "value", Value::String("cancelled".into()));
                        emit_action_if_present(ctx, node, "action");
                    }
                }
                "control" => {
                    comp_header(ui, ctx, node, &fallback);
                    let mut norm = ext_norm(amount, min, max);
                    let before = norm;
                    let label = comp_label(ctx, node, &fallback);
                    let resp = themed_slider(
                        ui,
                        ctx.compiled_theme.as_deref_mut(),
                        widget_id.with("ext-control"),
                        &mut norm,
                        &label,
                        vec2(200.0, 24.0),
                    );
                    if resp.changed() || (norm - before).abs() > 1e-5 {
                        comp_patch(
                            ctx,
                            node,
                            "amount",
                            json!(min + f64::from(norm) * (max - min)),
                        );
                    }
                    ui.label(
                        egui::RichText::new(format!("{amount:.2}{}", prop_str(ctx, node, "unit")))
                            .small(),
                    );
                    if ucm_id.contains("xy_pad")
                        || ucm_id.contains("gizmo")
                        || ucm_id.contains("handle")
                        || ucm_id.contains("cursor")
                        || ucm_id.contains("reticle")
                        || ucm_id.contains("crosshair")
                    {
                        ext_canvas(ui, ctx, node, widget_id, &ucm_id);
                    }
                }
                "selection" => {
                    comp_header(ui, ctx, node, &fallback);
                    if options.is_empty() {
                        let _ = comp_text(ui, ctx, node, "value", "Value");
                    } else if ucm_id.contains("rating") {
                        ui.horizontal(|ui| {
                            for star in 1..=5 {
                                let label = if (star as f64) <= amount {
                                    "★"
                                } else {
                                    "☆"
                                };
                                if comp_button(ui, ctx, node, label, false).clicked() {
                                    comp_patch(ctx, node, "amount", json!(star as f64));
                                }
                            }
                        });
                    } else {
                        comp_multi(ui, ctx, node, &options, true);
                    }
                }
                "list" => {
                    comp_header(ui, ctx, node, &fallback);
                    if options.is_empty() {
                        ui.label(egui::RichText::new("No items").small());
                    } else {
                        comp_select(ui, ctx, node, &options, false, None);
                    }
                }
                "table" => {
                    comp_header(ui, ctx, node, &fallback);
                    let columns = comp_options(ctx, node, "columns");
                    let rows = ext_rows(ctx, node);
                    if rows.is_empty() && options.is_empty() {
                        ui.label(egui::RichText::new("No rows").small());
                        return;
                    }
                    egui::Grid::new(widget_id.with("ext-table"))
                        .striped(true)
                        .show(ui, |ui| {
                            if !columns.is_empty() {
                                for col in &columns {
                                    ui.label(egui::RichText::new(col).strong());
                                }
                                ui.end_row();
                            }
                            if rows.is_empty() {
                                for (i, option) in options.iter().take(64).enumerate() {
                                    if comp_button(ui, ctx, node, option, *option == value)
                                        .clicked()
                                    {
                                        comp_patch(
                                            ctx,
                                            node,
                                            "value",
                                            Value::String(option.clone()),
                                        );
                                        comp_patch(ctx, node, "selected_index", json!(i));
                                    }
                                    ui.end_row();
                                }
                            } else {
                                for (i, row) in rows.iter().enumerate() {
                                    for (j, cell) in row.iter().enumerate() {
                                        if j == 0 {
                                            if comp_button(ui, ctx, node, cell, *cell == value)
                                                .clicked()
                                            {
                                                comp_patch(
                                                    ctx,
                                                    node,
                                                    "value",
                                                    Value::String(cell.clone()),
                                                );
                                                comp_patch(ctx, node, "selected_index", json!(i));
                                            }
                                        } else {
                                            ui.label(cell);
                                        }
                                    }
                                    ui.end_row();
                                }
                            }
                        });
                }
                "editor" | "document" => {
                    comp_header(ui, ctx, node, &fallback);
                    if !options.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            for option in options.iter().take(16) {
                                if comp_button(ui, ctx, node, option, *option == value).clicked() {
                                    comp_patch(ctx, node, "value", Value::String(option.clone()));
                                    emit_action_if_present(ctx, node, "action");
                                }
                            }
                        });
                    }
                    let initial = if text.is_empty() {
                        value.clone()
                    } else {
                        text.clone()
                    };
                    let mut edited = initial.clone();
                    let mono = ucm_id.contains("code")
                        || ucm_id.contains("terminal")
                        || ucm_id.contains("hex")
                        || ucm_id.contains("equation");
                    let resp = ui.add(
                        egui::TextEdit::multiline(&mut edited)
                            .desired_rows(6)
                            .desired_width(ui.available_width().clamp(180.0, 520.0))
                            .font(if mono {
                                egui::TextStyle::Monospace
                            } else {
                                egui::TextStyle::Body
                            }),
                    );
                    if resp.changed() && edited != initial {
                        comp_patch(ctx, node, "text", Value::String(edited.clone()));
                        comp_patch(ctx, node, "value", Value::String(edited));
                    }
                }
                "form" => {
                    comp_header(ui, ctx, node, &fallback);
                    if options.is_empty() {
                        let _ = comp_text(ui, ctx, node, "value", "Value");
                    } else {
                        for field in options.iter().take(24) {
                            ui.horizontal(|ui| {
                                ui.label(field);
                                if comp_button(ui, ctx, node, "Edit", false).clicked() {
                                    comp_patch(ctx, node, "value", Value::String(field.clone()));
                                }
                            });
                        }
                    }
                    ui.horizontal(|ui| {
                        if comp_button(ui, ctx, node, "Submit", true).clicked() {
                            emit_action_if_present(ctx, node, "action");
                        }
                        if comp_button(ui, ctx, node, "Reset", false).clicked() {
                            comp_patch(ctx, node, "value", Value::String(String::new()));
                        }
                    });
                }
                "media" => {
                    comp_header(ui, ctx, node, &fallback);
                    ext_canvas(ui, ctx, node, widget_id, &ucm_id);
                    ui.horizontal(|ui| {
                        for glyph in ["⏮", "▶", "⏸", "⏹", "⏭"] {
                            if comp_button(ui, ctx, node, glyph, false).clicked() {
                                comp_patch(ctx, node, "value", Value::String(glyph.to_owned()));
                                emit_action_if_present(ctx, node, "action");
                            }
                        }
                    });
                    if !options.is_empty() {
                        comp_select(ui, ctx, node, &options, true, None);
                    }
                }
                "agent" => {
                    comp_header(ui, ctx, node, &fallback);
                    if !text.is_empty() {
                        ui.label(&text);
                    }
                    if !options.is_empty() {
                        comp_select(ui, ctx, node, &options, false, None);
                    }
                    if ucm_id.contains("composer") || ucm_id.contains("template") {
                        let _ = comp_text(ui, ctx, node, "value", "Message…");
                        if comp_button(ui, ctx, node, "Send", true).clicked() {
                            emit_action_if_present(ctx, node, "action");
                        }
                    }
                    if ucm_id.contains("approval") {
                        ui.horizontal(|ui| {
                            if comp_button(ui, ctx, node, "Approve", true).clicked() {
                                comp_patch(ctx, node, "value", Value::String("approved".into()));
                                emit_action_if_present(ctx, node, "action");
                            }
                            if comp_button(ui, ctx, node, "Deny", false).clicked() {
                                comp_patch(ctx, node, "value", Value::String("denied".into()));
                            }
                        });
                    }
                    if ucm_id.contains("token") || ucm_id.contains("budget") {
                        ui.add(egui::ProgressBar::new(ext_norm(amount, min, max)));
                    }
                }
                "chart" | "canvas" | "game" => {
                    comp_header(ui, ctx, node, &fallback);
                    ext_canvas(ui, ctx, node, widget_id, &ucm_id);
                    if !value.is_empty() || !text.is_empty() {
                        ui.label(
                            egui::RichText::new(if value.is_empty() {
                                text.clone()
                            } else {
                                value.clone()
                            })
                            .small(),
                        );
                    }
                    if !options.is_empty() {
                        comp_select(ui, ctx, node, &options, true, None);
                    }
                }
                // status / display and any future archetype
                _ => {
                    comp_header(ui, ctx, node, &fallback);
                    let shown = if !value.is_empty() {
                        value.clone()
                    } else if !text.is_empty() {
                        text.clone()
                    } else {
                        format!("{amount:.2}{}", prop_str(ctx, node, "unit"))
                    };
                    ui.horizontal(|ui| {
                        let dot = if prop_bool(ctx, node, "checked", true) {
                            "●"
                        } else {
                            "○"
                        };
                        ui.label(dot);
                        ui.label(egui::RichText::new(shown).strong());
                    });
                    if !options.is_empty() {
                        comp_select(ui, ctx, node, &options, true, None);
                    }
                }
            }
        });
    });
}

// ---- Batch 8 compositions -------------------------------------------------
// Partial compositions over primitives that exist on main. One shared
// renderer; each kind keeps its own interaction semantics below. Host
// supplies options/state through bound props; interactions emit DataPatch
// events on the bound paths (and InvokeCall for an `action` call prop).

fn comp_patch(ctx: &mut RenderTraversalCtx<'_>, node: &A2uiComponentNode, key: &str, value: Value) {
    if let Some(path) = prop_path(node, key) {
        ctx.events.push(A2uiWidgetEvent::DataPatch { path, value });
    }
}

fn comp_options(ctx: &RenderTraversalCtx<'_>, node: &A2uiComponentNode, key: &str) -> Vec<String> {
    resolved_prop(ctx, node, key)
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

fn comp_label(ctx: &RenderTraversalCtx<'_>, node: &A2uiComponentNode, fallback: &str) -> String {
    let label = prop_str(ctx, node, "label");
    if label.is_empty() {
        fallback.to_owned()
    } else {
        label
    }
}

fn comp_header(
    ui: &mut Ui,
    ctx: &RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    fallback: &str,
) {
    let accessible = prop_str(ctx, node, "accessible_name");
    let text = if accessible.trim().is_empty() {
        comp_label(ctx, node, fallback)
    } else {
        accessible
    };
    let resp = ui.label(egui::RichText::new(text.clone()).strong());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text.as_str()));
}

fn comp_enabled(ctx: &RenderTraversalCtx<'_>, node: &A2uiComponentNode) -> bool {
    prop_bool(ctx, node, "enabled", true) && !prop_bool(ctx, node, "disabled", false)
}

fn comp_button(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    label: &str,
    selected: bool,
) -> Response {
    let resp = themed_button(ui, ctx.compiled_theme.as_deref_mut(), label, selected, true);
    let accessible = prop_str(ctx, node, "accessible_name");
    if !accessible.trim().is_empty() {
        ui.ctx().accesskit_node_builder(resp.id, |n| {
            n.set_label(format!("{accessible}: {label}"));
        });
    }
    resp
}

/// Single-select option buttons; patches `value` and `selected_index`.
fn comp_select(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    options: &[String],
    horizontal: bool,
    separator: Option<&str>,
) {
    let current = prop_str(ctx, node, "value");
    let render = |ui: &mut Ui, ctx: &mut RenderTraversalCtx<'_>| {
        for (index, option) in options.iter().enumerate() {
            if index > 0
                && let Some(sep) = separator
            {
                ui.label(sep);
            }
            if comp_button(ui, ctx, node, option, *option == current).clicked() {
                comp_patch(ctx, node, "value", Value::String(option.clone()));
                comp_patch(ctx, node, "selected_index", json!(index));
                emit_action_if_present(ctx, node, "action");
            }
        }
    };
    if horizontal {
        ui.horizontal_wrapped(|ui| render(ui, ctx));
    } else {
        ui.vertical(|ui| render(ui, ctx));
    }
}

/// Multi-select toggles; patches `selected_values` (full updated array).
fn comp_multi(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    options: &[String],
    checkboxes: bool,
) {
    let mut selected = comp_options(ctx, node, "selected_values");
    let mut changed = false;
    ui.vertical(|ui| {
        for option in options {
            let mut checked = selected.contains(option);
            let resp = if checkboxes {
                themed_checkbox(ui, ctx.compiled_theme.as_deref_mut(), &mut checked, option)
            } else {
                comp_button(ui, ctx, node, option, checked)
            };
            if resp.clicked() || (checkboxes && resp.changed()) {
                if checkboxes {
                    // themed_checkbox already flipped `checked`.
                } else {
                    checked = !checked;
                }
                if checked && !selected.contains(option) {
                    selected.push(option.clone());
                } else if !checked {
                    selected.retain(|item| item != option);
                }
                changed = true;
            }
        }
    });
    if changed {
        comp_patch(
            ctx,
            node,
            "selected_values",
            Value::Array(selected.into_iter().map(Value::String).collect()),
        );
    }
}

fn comp_text(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    key: &str,
    hint: &str,
) -> Option<String> {
    let value = prop_str(ctx, node, key);
    let mut text = value.clone();
    let resp = themed_text_input(
        ui,
        ctx.compiled_theme.as_deref_mut(),
        &mut text,
        hint,
        ui.available_width().clamp(120.0, 320.0),
    );
    let accessible = prop_str(ctx, node, "accessible_name");
    if !accessible.trim().is_empty() {
        ui.ctx().accesskit_node_builder(resp.id, |n| {
            n.set_label(accessible.clone());
        });
    }
    if resp.changed() && text != value {
        comp_patch(ctx, node, key, Value::String(text.clone()));
        Some(text)
    } else {
        None
    }
}

fn comp_filtered<'a>(options: &'a [String], query: &str) -> Vec<&'a String> {
    let needle = query.trim().to_lowercase();
    options
        .iter()
        .filter(|option| needle.is_empty() || option.to_lowercase().contains(&needle))
        .collect()
}

fn render_composition(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    widget_id: Id,
) {
    let ucm_id = ctx
        .catalog
        .lookup_component(&node.catalog_id, &node.component_type)
        .map(|component| component.ucm_id.clone())
        .unwrap_or_default();
    let enabled = comp_enabled(ctx, node);
    let options = comp_options(ctx, node, "options");
    let value = prop_str(ctx, node, "value");
    ui.add_enabled_ui(enabled, |ui| {
        ui.vertical(|ui| match ucm_id.as_str() {
            // -- Actions ---------------------------------------------------
            "ui.link" | "ui.command_link" => {
                let label = comp_label(ctx, node, "Link");
                let resp = ui.link(egui::RichText::new(&label).underline());
                if resp.clicked() {
                    let href = prop_str(ctx, node, "href");
                    comp_patch(
                        ctx,
                        node,
                        "value",
                        Value::String(if href.is_empty() { label.clone() } else { href }),
                    );
                    emit_action_if_present(ctx, node, "action");
                }
                let description = prop_str(ctx, node, "description");
                if ucm_id == "ui.command_link" && !description.is_empty() {
                    ui.label(egui::RichText::new(description).small());
                }
            }
            "ui.repeat_button" => {
                let label = comp_label(ctx, node, "Repeat");
                let count = prop_f64(ctx, node, "count", 0.0).round() as i64;
                let resp = comp_button(ui, ctx, node, &label, false);
                // Click fires once; holding repeats at repeat_delay_ms,
                // tracked in temp memory (no persistence, no idle writes).
                let delay = (prop_f64(ctx, node, "repeat_delay_ms", 120.0) / 1000.0).max(0.016);
                let now = ui.input(|input| input.time);
                let state_id = widget_id.with("repeat-last");
                let last: f64 = ui.ctx().data(|d| d.get_temp(state_id)).unwrap_or(0.0);
                let held = resp.is_pointer_button_down_on();
                if resp.clicked() || (held && now - last >= delay) {
                    ui.ctx().data_mut(|d| d.insert_temp(state_id, now));
                    comp_patch(ctx, node, "count", json!(count + 1));
                    emit_action_if_present(ctx, node, "action");
                }
                ui.label(egui::RichText::new(format!("Count: {count}")).small());
            }
            "ui.hold_to_confirm_button" => {
                let label = comp_label(ctx, node, "Hold to confirm");
                let hold_ms = prop_f64(ctx, node, "hold_ms", 1000.0).clamp(100.0, 10_000.0);
                let resp = comp_button(ui, ctx, node, &label, false);
                let now = ui.input(|input| input.time);
                let state_id = widget_id.with("hold-start");
                if resp.is_pointer_button_down_on() {
                    let start: f64 = ui.ctx().data(|d| d.get_temp(state_id)).unwrap_or_else(|| {
                        ui.ctx().data_mut(|d| d.insert_temp(state_id, now));
                        now
                    });
                    let fraction = ((now - start) * 1000.0 / hold_ms).clamp(0.0, 1.0);
                    ui.add(egui::ProgressBar::new(fraction as f32).desired_width(180.0));
                    if fraction >= 1.0 {
                        ui.ctx().data_mut(|d| d.remove::<f64>(state_id));
                        comp_patch(ctx, node, "confirmed", Value::Bool(true));
                        comp_patch(ctx, node, "value", Value::String("confirmed".into()));
                        emit_action_if_present(ctx, node, "action");
                    }
                } else {
                    ui.ctx().data_mut(|d| d.remove::<f64>(state_id));
                }
            }
            "ui.two_step_confirmation" => {
                let state_id = widget_id.with("two-step-armed");
                let armed: bool = ui.ctx().data(|d| d.get_temp(state_id)).unwrap_or(false);
                if !armed {
                    if comp_button(ui, ctx, node, &comp_label(ctx, node, "Delete"), false).clicked()
                    {
                        ui.ctx().data_mut(|d| d.insert_temp(state_id, true));
                    }
                } else {
                    ui.label("Are you sure?");
                    ui.horizontal(|ui| {
                        let confirm = {
                            let text = prop_str(ctx, node, "confirm_label");
                            if text.is_empty() {
                                "Confirm".to_owned()
                            } else {
                                text
                            }
                        };
                        if comp_button(ui, ctx, node, &confirm, true).clicked() {
                            ui.ctx().data_mut(|d| d.remove::<bool>(state_id));
                            comp_patch(ctx, node, "confirmed", Value::Bool(true));
                            comp_patch(ctx, node, "value", Value::String("confirmed".into()));
                            emit_action_if_present(ctx, node, "action");
                        }
                        if comp_button(ui, ctx, node, "Cancel", false).clicked() {
                            ui.ctx().data_mut(|d| d.remove::<bool>(state_id));
                        }
                    });
                }
            }
            "ui.button_group" | "ui.context_action_strip" => {
                comp_header(ui, ctx, node, "Actions");
                comp_select(ui, ctx, node, &options, true, None);
            }
            "ui.transport_controls" => {
                let playing = prop_bool(ctx, node, "playing", false);
                ui.horizontal(|ui| {
                    for (glyph, action) in [
                        ("⏮", "previous"),
                        (if playing { "⏸" } else { "▶" }, "play_pause"),
                        ("⏹", "stop"),
                        ("⏭", "next"),
                    ] {
                        if comp_button(ui, ctx, node, glyph, action == "play_pause" && playing)
                            .clicked()
                        {
                            comp_patch(ctx, node, "value", Value::String(action.into()));
                            if action == "play_pause" {
                                comp_patch(ctx, node, "playing", Value::Bool(!playing));
                            } else if action == "stop" {
                                comp_patch(ctx, node, "playing", Value::Bool(false));
                            }
                            emit_action_if_present(ctx, node, "action");
                        }
                    }
                });
            }
            "ui.overflow_action_menu" => {
                let mut chosen = None;
                let display = if value.is_empty() {
                    "More…".to_owned()
                } else {
                    value.clone()
                };
                let resp = themed_dropdown(
                    ui,
                    ctx.compiled_theme.as_deref_mut(),
                    widget_id.with("overflow-menu"),
                    &display,
                    140.0,
                    |ui, mut res| {
                        for option in &options {
                            if themed_button(ui, res.as_deref_mut(), option, *option == value, true)
                                .clicked()
                            {
                                chosen = Some(option.clone());
                            }
                        }
                    },
                );
                let _ = resp;
                if let Some(option) = chosen {
                    comp_patch(ctx, node, "value", Value::String(option));
                    emit_action_if_present(ctx, node, "action");
                }
            }
            "ui.undo_redo_controls" => {
                ui.horizontal(|ui| {
                    for (label, action, can) in [
                        ("Undo", "undo", prop_bool(ctx, node, "can_undo", true)),
                        ("Redo", "redo", prop_bool(ctx, node, "can_redo", true)),
                    ] {
                        let resp =
                            ui.add_enabled_ui(can, |ui| comp_button(ui, ctx, node, label, false));
                        if resp.inner.clicked() {
                            comp_patch(ctx, node, "value", Value::String(action.into()));
                            emit_action_if_present(ctx, node, "action");
                        }
                    }
                });
            }
            // -- Input compositions ---------------------------------------
            "ui.search_input" => {
                comp_header(ui, ctx, node, "Search");
                ui.horizontal(|ui| {
                    let _ = comp_text(ui, ctx, node, "value", "Search…");
                    if comp_button(ui, ctx, node, "Clear", false).clicked() {
                        comp_patch(ctx, node, "value", Value::String(String::new()));
                    }
                    if comp_button(ui, ctx, node, "Search", true).clicked() {
                        emit_action_if_present(ctx, node, "action");
                    }
                });
            }
            "ui.autocomplete_input" | "ui.command_palette" | "ui.quick_switcher" => {
                comp_header(
                    ui,
                    ctx,
                    node,
                    match ucm_id.as_str() {
                        "ui.command_palette" => "Command Palette",
                        "ui.quick_switcher" => "Quick Switcher",
                        _ => "Autocomplete",
                    },
                );
                let _ = comp_text(ui, ctx, node, "value", "Type to filter…");
                let matches = comp_filtered(&options, &value);
                if matches.is_empty() {
                    ui.label(egui::RichText::new("No matches").small());
                }
                for option in matches.iter().take(12) {
                    if comp_button(ui, ctx, node, option, false).clicked() {
                        comp_patch(ctx, node, "value", Value::String((*option).clone()));
                        emit_action_if_present(ctx, node, "action");
                    }
                }
            }
            "ui.one_time_code_input" => {
                comp_header(ui, ctx, node, "One-time code");
                let length = prop_f64(ctx, node, "length", 6.0).round().clamp(1.0, 16.0) as usize;
                if let Some(text) = comp_text(ui, ctx, node, "value", "Code") {
                    let digits: String = text
                        .chars()
                        .filter(|c| c.is_ascii_digit())
                        .take(length)
                        .collect();
                    if digits != text {
                        comp_patch(ctx, node, "value", Value::String(digits));
                    }
                }
                ui.horizontal(|ui| {
                    for index in 0..length {
                        let ch = value.chars().nth(index).unwrap_or('·');
                        ui.label(egui::RichText::new(ch.to_string()).monospace().strong());
                    }
                });
            }
            "ui.token_input" | "ui.tag_editor" => {
                comp_header(
                    ui,
                    ctx,
                    node,
                    if ucm_id == "ui.tag_editor" {
                        "Tags"
                    } else {
                        "Tokens"
                    },
                );
                let mut selected = comp_options(ctx, node, "selected_values");
                let mut changed = false;
                ui.horizontal_wrapped(|ui| {
                    for token in selected.clone() {
                        if comp_button(ui, ctx, node, &format!("{token} ×"), true).clicked() {
                            selected.retain(|item| item != &token);
                            changed = true;
                        }
                    }
                });
                let draft_id = widget_id.with("token-draft");
                let mut draft: String = ui.ctx().data(|d| d.get_temp(draft_id)).unwrap_or_default();
                let resp = themed_text_input(
                    ui,
                    ctx.compiled_theme.as_deref_mut(),
                    &mut draft,
                    "Add and press Enter",
                    220.0,
                );
                let enter =
                    resp.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter));
                if (enter || comp_button(ui, ctx, node, "Add", false).clicked())
                    && !draft.trim().is_empty()
                    && !selected.contains(&draft.trim().to_owned())
                {
                    selected.push(draft.trim().to_owned());
                    draft.clear();
                    changed = true;
                }
                ui.ctx().data_mut(|d| d.insert_temp(draft_id, draft));
                // Tag editor also offers host suggestions.
                if ucm_id == "ui.tag_editor" {
                    ui.horizontal_wrapped(|ui| {
                        for option in &options {
                            if !selected.contains(option)
                                && comp_button(ui, ctx, node, option, false).clicked()
                            {
                                selected.push(option.clone());
                                changed = true;
                            }
                        }
                    });
                }
                if changed {
                    comp_patch(
                        ctx,
                        node,
                        "selected_values",
                        Value::Array(selected.into_iter().map(Value::String).collect()),
                    );
                }
            }
            "ui.rich_text_inline_field" => {
                comp_header(ui, ctx, node, "Rich text");
                ui.horizontal(|ui| {
                    for (label, key) in [("B", "bold"), ("I", "italic"), ("U", "underline")] {
                        let on = prop_bool(ctx, node, key, false);
                        if comp_button(ui, ctx, node, label, on).clicked() {
                            comp_patch(ctx, node, key, Value::Bool(!on));
                        }
                    }
                });
                // Real rich-text rendering of **bold** *italic* __underline__
                // markup plus the B/I/U base state.
                render_rich_text(
                    ui,
                    &value,
                    prop_bool(ctx, node, "bold", false),
                    prop_bool(ctx, node, "italic", false),
                    prop_bool(ctx, node, "underline", false),
                );
                let mut text = value.clone();
                let resp = ui.add(
                    egui::TextEdit::multiline(&mut text)
                        .desired_rows(3)
                        .desired_width(ui.available_width().clamp(160.0, 420.0)),
                );
                if resp.changed() && text != value {
                    comp_patch(ctx, node, "value", Value::String(text));
                }
            }
            "ui.formula_input" => {
                comp_header(ui, ctx, node, "Formula");
                let _ = comp_text(ui, ctx, node, "value", "=SUM(A1:A3)");
                let balanced = value.chars().fold(0i32, |depth, c| match c {
                    '(' => depth + 1,
                    ')' => depth - 1,
                    _ => depth,
                }) == 0;
                let valid = value.is_empty() || (value.starts_with('=') && balanced);
                let variables = comp_options(ctx, node, "variables");
                let evaluated = if valid && !value.is_empty() {
                    evaluate_formula(&value, &variables)
                } else {
                    None
                };
                ui.label(
                    egui::RichText::new(match (valid, evaluated) {
                        (false, _) => {
                            "Formula must start with = and balance parentheses".to_owned()
                        }
                        (true, Some(result)) => format!("= {result}"),
                        (true, None) if value.is_empty() => "Enter a formula".to_owned(),
                        (true, None) => "Could not evaluate (unknown cell/function)".to_owned(),
                    })
                    .small(),
                );
                if let Some(result) = evaluated {
                    comp_patch(ctx, node, "result", json!(result));
                }
            }
            "ui.shortcut_recorder" => {
                comp_header(ui, ctx, node, "Shortcut");
                let state_id = widget_id.with("shortcut-recording");
                let recording: bool = ui.ctx().data(|d| d.get_temp(state_id)).unwrap_or(false);
                ui.horizontal(|ui| {
                    ui.label(if value.is_empty() {
                        "None".to_owned()
                    } else {
                        value.clone()
                    });
                    if comp_button(
                        ui,
                        ctx,
                        node,
                        if recording { "Press keys…" } else { "Record" },
                        recording,
                    )
                    .clicked()
                    {
                        ui.ctx().data_mut(|d| d.insert_temp(state_id, !recording));
                    }
                    if comp_button(ui, ctx, node, "Clear", false).clicked() {
                        comp_patch(ctx, node, "value", Value::String(String::new()));
                    }
                });
                if recording {
                    let captured = ui.input(|input| {
                        input.events.iter().find_map(|event| match event {
                            egui::Event::Key {
                                key,
                                pressed: true,
                                modifiers,
                                ..
                            } => Some((*key, *modifiers)),
                            _ => None,
                        })
                    });
                    if let Some((key, modifiers)) = captured {
                        ui.ctx().data_mut(|d| d.remove::<bool>(state_id));
                        if key != egui::Key::Escape {
                            let mut parts = Vec::new();
                            if modifiers.ctrl {
                                parts.push("Ctrl".to_owned());
                            }
                            if modifiers.alt {
                                parts.push("Alt".to_owned());
                            }
                            if modifiers.shift {
                                parts.push("Shift".to_owned());
                            }
                            if modifiers.mac_cmd || modifiers.command {
                                parts.push("Cmd".to_owned());
                            }
                            parts.push(format!("{key:?}"));
                            comp_patch(ctx, node, "value", Value::String(parts.join("+")));
                        }
                    }
                }
            }
            "ui.range_text_input" => {
                comp_header(ui, ctx, node, "Range");
                ui.horizontal(|ui| {
                    ui.label("From");
                    let _ = comp_text(ui, ctx, node, "start_value", "Start");
                    ui.label("To");
                    let _ = comp_text(ui, ctx, node, "end_value", "End");
                });
                let start = prop_str(ctx, node, "start_value");
                let end = prop_str(ctx, node, "end_value");
                if let (Ok(a), Ok(b)) = (start.parse::<f64>(), end.parse::<f64>())
                    && a > b
                {
                    ui.label(egui::RichText::new("Start must not exceed end").small());
                }
            }
            // -- Selection compositions -----------------------------------
            "ui.multi_select_dropdown" | "ui.checklist_selector" => {
                comp_header(
                    ui,
                    ctx,
                    node,
                    if ucm_id == "ui.checklist_selector" {
                        "Checklist"
                    } else {
                        "Select"
                    },
                );
                comp_multi(ui, ctx, node, &options, true);
            }
            "ui.discrete_slider" => {
                comp_header(ui, ctx, node, "Value");
                let min = prop_f64(ctx, node, "min", 0.0);
                let max = prop_f64(ctx, node, "max", 10.0);
                let step = prop_f64(ctx, node, "step", 1.0).abs().max(1e-6);
                let current = value.parse::<f64>().unwrap_or(min).clamp(min, max);
                let span = (max - min).abs().max(step);
                let mut norm = (((current - min) / span) as f32).clamp(0.0, 1.0);
                let before = norm;
                let label = comp_label(ctx, node, "Value");
                let resp = themed_slider(
                    ui,
                    ctx.compiled_theme.as_deref_mut(),
                    widget_id.with("discrete-slider"),
                    &mut norm,
                    &label,
                    vec2(180.0, 22.0),
                );
                if resp.changed() || (norm - before).abs() > 1e-5 {
                    let raw = min + f64::from(norm) * (max - min);
                    let snapped = (min + ((raw - min) / step).round() * step).clamp(min, max);
                    comp_patch(ctx, node, "value", json!(snapped));
                    comp_patch(
                        ctx,
                        node,
                        "selected_index",
                        json!(((snapped - min) / step).round() as i64),
                    );
                }
                ui.label(egui::RichText::new(format!("{current}")).small());
            }
            // -- Navigation ------------------------------------------------
            "ui.breadcrumb" => {
                comp_select(ui, ctx, node, &options, true, Some("›"));
            }
            "ui.navigation_rail"
            | "ui.navigation_sidebar"
            | "ui.anchor_navigation"
            | "ui.jump_list" => {
                comp_header(ui, ctx, node, "Navigation");
                comp_select(ui, ctx, node, &options, false, None);
            }
            "ui.tree_navigation" => {
                comp_header(ui, ctx, node, "Tree");
                // Options are slash paths; indent by depth, label is the
                // final segment, value patches the full path.
                ui.vertical(|ui| {
                    for (index, option) in options.iter().enumerate() {
                        let depth = option.matches('/').count();
                        let leaf = option.rsplit('/').next().unwrap_or(option);
                        ui.horizontal(|ui| {
                            ui.add_space((depth as f32) * 14.0);
                            if comp_button(ui, ctx, node, leaf, *option == value).clicked() {
                                comp_patch(ctx, node, "value", Value::String(option.clone()));
                                comp_patch(ctx, node, "selected_index", json!(index));
                                emit_action_if_present(ctx, node, "action");
                            }
                        });
                    }
                });
            }
            "ui.accordion" => {
                comp_header(ui, ctx, node, "Sections");
                ui.vertical(|ui| {
                    for (index, option) in options.iter().enumerate() {
                        let open = *option == value;
                        let label = format!("{} {option}", if open { "▾" } else { "▸" });
                        if comp_button(ui, ctx, node, &label, open).clicked() {
                            comp_patch(
                                ctx,
                                node,
                                "value",
                                Value::String(if open { String::new() } else { option.clone() }),
                            );
                            comp_patch(ctx, node, "selected_index", json!(index));
                        }
                    }
                });
            }
            "ui.pagination" => {
                let page = prop_f64(ctx, node, "page", 1.0).round() as i64;
                let total = (prop_f64(ctx, node, "total_pages", 1.0).round() as i64).max(1);
                let page = page.clamp(1, total);
                ui.horizontal_wrapped(|ui| {
                    if comp_button(ui, ctx, node, "‹ Prev", false).clicked() && page > 1 {
                        comp_patch(ctx, node, "page", json!(page - 1));
                    }
                    // Bounded window around the current page.
                    let start = (page - 2).max(1);
                    let end = (page + 2).min(total);
                    for candidate in start..=end {
                        if comp_button(ui, ctx, node, &candidate.to_string(), candidate == page)
                            .clicked()
                        {
                            comp_patch(ctx, node, "page", json!(candidate));
                        }
                    }
                    if comp_button(ui, ctx, node, "Next ›", false).clicked() && page < total {
                        comp_patch(ctx, node, "page", json!(page + 1));
                    }
                    ui.label(format!("Page {page} of {total}"));
                });
            }
            "ui.wizard_stepper" => {
                comp_header(ui, ctx, node, "Steps");
                let current = prop_f64(ctx, node, "selected_index", 0.0).round() as i64;
                ui.horizontal_wrapped(|ui| {
                    for (index, option) in options.iter().enumerate() {
                        let marker = if (index as i64) < current {
                            "✓"
                        } else {
                            "○"
                        };
                        let label = format!("{marker} {}. {option}", index + 1);
                        if comp_button(ui, ctx, node, &label, index as i64 == current).clicked() {
                            comp_patch(ctx, node, "selected_index", json!(index));
                            comp_patch(ctx, node, "value", Value::String(option.clone()));
                        }
                    }
                });
                ui.horizontal(|ui| {
                    if comp_button(ui, ctx, node, "Back", false).clicked() && current > 0 {
                        comp_patch(ctx, node, "selected_index", json!(current - 1));
                    }
                    if comp_button(ui, ctx, node, "Next", true).clicked()
                        && (current as usize) + 1 < options.len()
                    {
                        comp_patch(ctx, node, "selected_index", json!(current + 1));
                    }
                });
            }
            "ui.back_forward_navigation" => {
                ui.horizontal(|ui| {
                    for (label, action, can) in [
                        ("‹ Back", "back", prop_bool(ctx, node, "can_go_back", true)),
                        (
                            "Forward ›",
                            "forward",
                            prop_bool(ctx, node, "can_go_forward", true),
                        ),
                    ] {
                        let resp =
                            ui.add_enabled_ui(can, |ui| comp_button(ui, ctx, node, label, false));
                        if resp.inner.clicked() {
                            comp_patch(ctx, node, "value", Value::String(action.into()));
                            emit_action_if_present(ctx, node, "action");
                        }
                    }
                });
                if !options.is_empty() {
                    comp_select(ui, ctx, node, &options, false, None);
                }
            }
            "ui.search_results_navigator" => {
                comp_header(ui, ctx, node, "Search results");
                let _ = comp_text(ui, ctx, node, "value", "Search…");
                let count = prop_f64(ctx, node, "result_count", options.len() as f64)
                    .round()
                    .max(0.0) as i64;
                ui.label(format!("{count} result(s)"));
                let matches = comp_filtered(&options, &value);
                for option in matches.iter().take(12) {
                    if comp_button(ui, ctx, node, option, false).clicked() {
                        comp_patch(ctx, node, "value", Value::String((*option).clone()));
                        emit_action_if_present(ctx, node, "action");
                    }
                }
            }
            "ui.overflow_tabs" => {
                let max_visible = prop_f64(ctx, node, "max_visible", 4.0)
                    .round()
                    .clamp(1.0, 64.0) as usize;
                let (visible, overflow) = if options.len() > max_visible {
                    options.split_at(max_visible)
                } else {
                    (&options[..], &[][..])
                };
                comp_select(ui, ctx, node, visible, true, None);
                if !overflow.is_empty() {
                    let mut chosen = None;
                    let _ = themed_dropdown(
                        ui,
                        ctx.compiled_theme.as_deref_mut(),
                        widget_id.with("overflow-tabs"),
                        "More tabs…",
                        140.0,
                        |ui, mut res| {
                            for option in overflow {
                                if themed_button(
                                    ui,
                                    res.as_deref_mut(),
                                    option,
                                    *option == value,
                                    true,
                                )
                                .clicked()
                                {
                                    chosen = Some(option.clone());
                                }
                            }
                        },
                    );
                    if let Some(option) = chosen {
                        comp_patch(ctx, node, "value", Value::String(option));
                        emit_action_if_present(ctx, node, "action");
                    }
                }
            }
            "ui.docking_zone_selector" => {
                comp_header(ui, ctx, node, "Dock zone");
                let zones: Vec<String> = if options.is_empty() {
                    ["Left", "Top", "Center", "Bottom", "Right"]
                        .iter()
                        .map(|zone| (*zone).to_owned())
                        .collect()
                } else {
                    options.clone()
                };
                // Zone buttons in a cross layout (host maps the value to a
                // docking operation; this widget only selects the zone).
                comp_select(ui, ctx, node, &zones, true, None);
            }
            _ => {
                ui.label(unsupported_renderer_message(&ucm_id));
            }
        });
    });
}

// ---------------------------------------------------------------------------
// Batch 7 pickers: compositions over existing primitives (button, dropdown,
// text input, slider, list). One shared renderer; each picker is a canonical
// UCM composition contract in ucm_discovery.rs, maturity Partial with the
// limits declared there. No picker writes to storage; the file/directory
// choosers read one bounded, non-recursive directory listing and cache it
// in egui temp memory until Refresh (storage-endurance principle).
// ---------------------------------------------------------------------------

const PICKER_MAX_ENTRIES_CAP: usize = 1000;

fn picker_patch(
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    key: &str,
    value: Value,
) {
    if let Some(path) = prop_path(node, key) {
        ctx.events.push(A2uiWidgetEvent::DataPatch { path, value });
    }
}

fn picker_label(ctx: &RenderTraversalCtx<'_>, node: &A2uiComponentNode, fallback: &str) -> String {
    let label = prop_str(ctx, node, "label");
    if label.is_empty() {
        fallback.to_owned()
    } else {
        label
    }
}

fn picker_enabled(ctx: &RenderTraversalCtx<'_>, node: &A2uiComponentNode) -> bool {
    prop_bool(ctx, node, "enabled", true) && !prop_bool(ctx, node, "disabled", false)
}

fn picker_options(
    ctx: &RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    key: &str,
) -> Vec<String> {
    resolved_prop(ctx, node, key)
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|v| v.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

fn picker_header(
    ui: &mut Ui,
    ctx: &RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    fallback: &str,
) {
    let label = picker_label(ctx, node, fallback);
    let accessible = prop_str(ctx, node, "accessible_name");
    let text = if accessible.trim().is_empty() {
        label
    } else {
        accessible
    };
    ui.label(egui::RichText::new(text).strong());
}

/// Dropdown composition (ui.dropdown primitive): returns the chosen option.
fn picker_dropdown(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    widget_id: Id,
    salt: &str,
    current: &str,
    options: &[String],
) -> Option<String> {
    let display = if current.is_empty() {
        "Select...".to_owned()
    } else {
        current.to_owned()
    };
    let mut chosen = None;
    let resp = themed_dropdown(
        ui,
        ctx.compiled_theme.as_deref_mut(),
        widget_id.with(salt),
        &display,
        140.0,
        |ui, mut res| {
            for opt in options {
                if themed_button(ui, res.as_deref_mut(), opt, opt == current, true).clicked() {
                    chosen = Some(opt.clone());
                }
            }
        },
    );
    apply_accessible_label(ui, ctx, node, &resp);
    chosen
}

/// Text-input composition: returns the edited text when it changed.
fn picker_text(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    value: &str,
    hint: &str,
) -> Option<String> {
    let mut text = value.to_owned();
    let resp = themed_text_input(
        ui,
        ctx.compiled_theme.as_deref_mut(),
        &mut text,
        hint,
        ui.available_width().clamp(120.0, 260.0),
    );
    apply_accessible_label(ui, ctx, node, &resp);
    (resp.changed() && text != value).then_some(text)
}

fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(year) {
                29
            } else {
                28
            }
        }
        _ => 30,
    }
}

/// Parse a strict ISO `YYYY-MM-DD` date. Returns (year, month, day).
fn parse_iso_date(value: &str) -> Option<(i32, u32, u32)> {
    let mut parts = value.split('-');
    let (year_s, month_s, day_s) = (parts.next()?, parts.next()?, parts.next()?);
    if year_s.len() != 4 || month_s.len() != 2 || day_s.len() != 2 {
        return None;
    }
    let year: i32 = year_s.parse().ok()?;
    let month: u32 = month_s.parse().ok()?;
    let day: u32 = day_s.parse().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&month) {
        return None;
    }
    if day == 0 || day > days_in_month(year, month) {
        return None;
    }
    Some((year, month, day))
}

fn format_iso_date(year: i32, month: u32, day: u32) -> String {
    format!("{year:04}-{month:02}-{day:02}")
}

/// Day of week for a Gregorian date, 0 = Monday .. 6 = Sunday (Sakamoto).
fn weekday_monday0(year: i32, month: u32, day: u32) -> u32 {
    const T: [i32; 12] = [0, 3, 2, 5, 0, 3, 5, 1, 4, 6, 2, 4];
    let y = if month < 3 { year - 1 } else { year };
    let sunday0 =
        (y + y / 4 - y / 100 + y / 400 + T[(month - 1) as usize] + day as i32).rem_euclid(7);
    ((sunday0 + 6) % 7) as u32
}

const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// Calendar-grid composition. `selected` is the highlighted ISO date (may be
/// empty/invalid); returns the ISO date the user clicked, if any. The
/// displayed month lives in egui temp memory, seeded from `selected`.
fn picker_calendar(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    widget_id: Id,
    selected: &str,
    min: &str,
    max: &str,
) -> Option<String> {
    let state_id = widget_id.with("picker-calendar-month");
    let seed = parse_iso_date(selected).unwrap_or((2026, 1, 1));
    let mut shown: (i32, u32) = ui
        .ctx()
        .data(|data| data.get_temp::<(i32, u32)>(state_id))
        .unwrap_or((seed.0, seed.1));
    let mut picked = None;
    ui.horizontal(|ui| {
        if themed_button(ui, ctx.compiled_theme.as_deref_mut(), "<", false, true).clicked() {
            shown = if shown.1 == 1 {
                (shown.0 - 1, 12)
            } else {
                (shown.0, shown.1 - 1)
            };
        }
        let locale = prop_str(ctx, node, "locale");
        ui.label(format!(
            "{} {}",
            localized_month_names(&locale)[(shown.1 - 1) as usize],
            shown.0
        ));
        if themed_button(ui, ctx.compiled_theme.as_deref_mut(), ">", false, true).clicked() {
            shown = if shown.1 == 12 {
                (shown.0 + 1, 1)
            } else {
                (shown.0, shown.1 + 1)
            };
        }
    });
    ui.ctx().data_mut(|data| data.insert_temp(state_id, shown));
    let (year, month) = shown;
    egui::Grid::new(widget_id.with("picker-calendar-grid"))
        .spacing([2.0, 2.0])
        .show(ui, |ui| {
            let locale = prop_str(ctx, node, "locale");
            let week_start = {
                let named = prop_str(ctx, node, "week_start");
                match named.to_lowercase().as_str() {
                    "sunday" | "sun" => 6,
                    "monday" | "mon" => 0,
                    "saturday" | "sat" => 5,
                    _ => (prop_f64(ctx, node, "week_start_day", 0.0).round() as i64).rem_euclid(7)
                        as u32,
                }
            };
            let names = localized_weekday_names(&locale);
            for offset in 0..7 {
                ui.label(
                    egui::RichText::new(names[((week_start + offset) % 7) as usize])
                        .small()
                        .strong(),
                );
            }
            ui.end_row();
            let lead = (weekday_monday0(year, month, 1) + 7 - week_start) % 7;
            for _ in 0..lead {
                ui.label("");
            }
            let mut column = lead;
            for day in 1..=days_in_month(year, month) {
                let iso = format_iso_date(year, month, day);
                let disabled_dates = picker_options(ctx, node, "disabled_dates");
                let in_range = (min.is_empty() || iso.as_str() >= min)
                    && (max.is_empty() || iso.as_str() <= max)
                    && !disabled_dates.iter().any(|d| d == &iso);
                let resp = themed_button(
                    ui,
                    ctx.compiled_theme.as_deref_mut(),
                    &day.to_string(),
                    iso == selected,
                    in_range,
                );
                ui.ctx().accesskit_node_builder(resp.id, |builder| {
                    builder.set_label(iso.clone());
                });
                if in_range && resp.clicked() {
                    picked = Some(iso);
                }
                column += 1;
                if column == 7 {
                    column = 0;
                    ui.end_row();
                }
            }
        });
    let _ = node;
    picked
}

fn render_date_picker(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    widget_id: Id,
) {
    picker_header(ui, ctx, node, "Date");
    let value = prop_str(ctx, node, "value");
    if let Some(text) = picker_text(ui, ctx, node, &value, "YYYY-MM-DD")
        && parse_iso_date(&text).is_some()
    {
        picker_patch(ctx, node, "value", Value::String(text));
    }
    if !value.is_empty() && parse_iso_date(&value).is_none() {
        ui.label(egui::RichText::new("Invalid date, expected YYYY-MM-DD").small());
    }
    let min = prop_str(ctx, node, "min");
    let max = prop_str(ctx, node, "max");
    if let Some(iso) = picker_calendar(ui, ctx, node, widget_id, &value, &min, &max) {
        picker_patch(ctx, node, "value", Value::String(iso));
    }
}

fn render_date_range_picker(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    widget_id: Id,
) {
    picker_header(ui, ctx, node, "Date range");
    let start = prop_str(ctx, node, "start_value");
    let end = prop_str(ctx, node, "end_value");
    let mode_id = widget_id.with("picker-range-end");
    let mut editing_end: bool = ui
        .ctx()
        .data(|d| d.get_temp::<bool>(mode_id))
        .unwrap_or(false);
    ui.horizontal(|ui| {
        if themed_button(
            ui,
            ctx.compiled_theme.as_deref_mut(),
            &format!("Start: {start}"),
            !editing_end,
            true,
        )
        .clicked()
        {
            editing_end = false;
        }
        if themed_button(
            ui,
            ctx.compiled_theme.as_deref_mut(),
            &format!("End: {end}"),
            editing_end,
            true,
        )
        .clicked()
        {
            editing_end = true;
        }
    });
    ui.ctx().data_mut(|d| d.insert_temp(mode_id, editing_end));
    let min = prop_str(ctx, node, "min");
    let max = prop_str(ctx, node, "max");
    let selected = if editing_end { &end } else { &start };
    if let Some(iso) = picker_calendar(ui, ctx, node, widget_id, selected, &min, &max) {
        // Keep the range ordered: picking an end before the start (or a
        // start after the end) swaps the two values in one patch pair.
        if editing_end && !start.is_empty() && iso < start {
            picker_patch(ctx, node, "start_value", Value::String(iso));
            picker_patch(ctx, node, "end_value", Value::String(start));
        } else if !editing_end && !end.is_empty() && iso > end {
            picker_patch(ctx, node, "start_value", Value::String(end));
            picker_patch(ctx, node, "end_value", Value::String(iso));
        } else if editing_end {
            picker_patch(ctx, node, "end_value", Value::String(iso));
        } else {
            picker_patch(ctx, node, "start_value", Value::String(iso));
        }
    }
}

/// Parse strict `HH:MM` (24-hour). Returns (hour, minute).
fn parse_hh_mm(value: &str) -> Option<(u32, u32)> {
    let (h, m) = value.split_once(':')?;
    if h.len() != 2 || m.len() != 2 {
        return None;
    }
    let hour: u32 = h.parse().ok()?;
    let minute: u32 = m.parse().ok()?;
    (hour < 24 && minute < 60).then_some((hour, minute))
}

#[allow(clippy::too_many_arguments)]
fn render_time_controls(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    widget_id: Id,
    hour: u32,
    minute: u32,
    step: u32,
    use_24h: bool,
) -> Option<(u32, u32)> {
    let step = step.clamp(1, 60);
    let mut result = None;
    ui.horizontal(|ui| {
        let hours: Vec<String> = if use_24h {
            (0..24).map(|h| format!("{h:02}")).collect()
        } else {
            (1..=12).map(|h| format!("{h:02}")).collect()
        };
        let hour_display = if use_24h {
            format!("{hour:02}")
        } else {
            let h12 = if hour.is_multiple_of(12) {
                12
            } else {
                hour % 12
            };
            format!("{h12:02}")
        };
        if let Some(chosen) = picker_dropdown(
            ui,
            ctx,
            node,
            widget_id,
            "picker-hour",
            &hour_display,
            &hours,
        ) && let Ok(parsed) = chosen.parse::<u32>()
        {
            let new_hour = if use_24h {
                parsed
            } else if hour >= 12 {
                if parsed == 12 { 12 } else { parsed + 12 }
            } else if parsed == 12 {
                0
            } else {
                parsed
            };
            result = Some((new_hour, minute));
        }
        ui.label(":");
        let minutes: Vec<String> = (0..60)
            .step_by(step as usize)
            .map(|m| format!("{m:02}"))
            .collect();
        if let Some(chosen) = picker_dropdown(
            ui,
            ctx,
            node,
            widget_id,
            "picker-minute",
            &format!("{minute:02}"),
            &minutes,
        ) && let Ok(parsed) = chosen.parse::<u32>()
        {
            result = Some((hour, parsed));
        }
        if !use_24h {
            let period = if hour >= 12 { "PM" } else { "AM" };
            let periods = vec!["AM".to_owned(), "PM".to_owned()];
            if let Some(chosen) =
                picker_dropdown(ui, ctx, node, widget_id, "picker-period", period, &periods)
            {
                let base = hour % 12;
                result = Some((if chosen == "PM" { base + 12 } else { base }, minute));
            }
        }
    });
    result
}

fn parse_hh_mm_ss(value: &str) -> Option<(u32, u32, u32)> {
    let mut parts = value.split(':');
    let h: u32 = parts.next()?.parse().ok()?;
    let m: u32 = parts.next()?.parse().ok()?;
    let sec: u32 = parts
        .next()
        .map(|s| s.parse())
        .transpose()
        .ok()?
        .unwrap_or(0);
    (h < 24 && m < 60 && sec < 60 && parts.next().is_none()).then_some((h, m, sec))
}

fn render_time_picker(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    widget_id: Id,
) {
    picker_header(ui, ctx, node, "Time");
    let value = prop_str(ctx, node, "value");
    let show_seconds = prop_bool(ctx, node, "show_seconds", false);
    if let Some(text) = picker_text(
        ui,
        ctx,
        node,
        &value,
        if show_seconds { "HH:MM:SS" } else { "HH:MM" },
    ) && parse_hh_mm_ss(&text).is_some()
    {
        picker_patch(ctx, node, "value", Value::String(text));
    }
    let (hour, minute, second) = parse_hh_mm_ss(&value).unwrap_or((0, 0, 0));
    let timezone = prop_str(ctx, node, "timezone");
    if !timezone.is_empty() {
        ui.label(egui::RichText::new(format!("Timezone: {timezone}")).small());
    }
    if show_seconds {
        ui.horizontal(|ui| {
            ui.label("Seconds");
            let mut norm = second as f32 / 59.0;
            let before = norm;
            let resp = themed_slider(
                ui,
                ctx.compiled_theme.as_deref_mut(),
                widget_id.with("picker-seconds"),
                &mut norm,
                "Seconds",
                vec2(120.0, 22.0),
            );
            ui.label(format!("{second:02}"));
            if resp.changed() || (norm - before).abs() > f32::EPSILON {
                let sec = (norm.clamp(0.0, 1.0) * 59.0).round() as u32;
                picker_patch(
                    ctx,
                    node,
                    "value",
                    Value::String(format!("{hour:02}:{minute:02}:{sec:02}")),
                );
            }
        });
    }
    let step = prop_f64(ctx, node, "minute_step", 1.0)
        .round()
        .clamp(1.0, 60.0) as u32;
    let use_24h = prop_bool(ctx, node, "use_24h", true);
    if let Some((h, m)) =
        render_time_controls(ui, ctx, node, widget_id, hour, minute, step, use_24h)
    {
        let formatted = if show_seconds {
            format!("{h:02}:{m:02}:{second:02}")
        } else {
            format!("{h:02}:{m:02}")
        };
        picker_patch(ctx, node, "value", Value::String(formatted));
    }
}

fn render_date_time_picker(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    widget_id: Id,
) {
    picker_header(ui, ctx, node, "Date and time");
    let value = prop_str(ctx, node, "value");
    let (date_part, time_part) = value.split_once('T').unwrap_or((value.as_str(), "00:00"));
    let date_part = date_part.to_owned();
    let (hour, minute) = parse_hh_mm(time_part).unwrap_or((0, 0));
    let min = prop_str(ctx, node, "min");
    let max = prop_str(ctx, node, "max");
    let min_date = min.split('T').next().unwrap_or("").to_owned();
    let max_date = max.split('T').next().unwrap_or("").to_owned();
    if let Some(iso) = picker_calendar(ui, ctx, node, widget_id, &date_part, &min_date, &max_date) {
        picker_patch(
            ctx,
            node,
            "value",
            Value::String(format!("{iso}T{hour:02}:{minute:02}")),
        );
    }
    let step = prop_f64(ctx, node, "minute_step", 1.0)
        .round()
        .clamp(1.0, 60.0) as u32;
    if let Some((h, m)) = render_time_controls(ui, ctx, node, widget_id, hour, minute, step, true) {
        let date = if parse_iso_date(&date_part).is_some() {
            date_part
        } else {
            "2026-01-01".to_owned()
        };
        picker_patch(
            ctx,
            node,
            "value",
            Value::String(format!("{date}T{h:02}:{m:02}")),
        );
    }
}

fn parse_hex_color(value: &str) -> Option<(u8, u8, u8)> {
    let hex = value.trim().strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    Some((
        u8::from_str_radix(&hex[0..2], 16).ok()?,
        u8::from_str_radix(&hex[2..4], 16).ok()?,
        u8::from_str_radix(&hex[4..6], 16).ok()?,
    ))
}

fn format_hex_color(r: u8, g: u8, b: u8) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}

const COLOR_PRESETS: [&str; 12] = [
    "#000000", "#FFFFFF", "#E53935", "#FB8C00", "#FDD835", "#43A047", "#00ACC1", "#1E88E5",
    "#5E35B1", "#D81B60", "#6D4C41", "#757575",
];

fn render_color_picker(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    widget_id: Id,
) {
    picker_header(ui, ctx, node, "Color");
    let value = prop_str(ctx, node, "value");
    let (r, g, b) = parse_hex_color(&value).unwrap_or((0, 0, 0));
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(vec2(36.0, 24.0), egui::Sense::hover());
        ui.painter()
            .rect_filled(rect, 3.0, Color32::from_rgb(r, g, b));
        ui.painter().rect_stroke(
            rect,
            3.0,
            Stroke::new(1.0, ui.visuals().text_color()),
            StrokeKind::Inside,
        );
        if let Some(text) = picker_text(ui, ctx, node, &value, "#RRGGBB")
            && let Some((nr, ng, nb)) = parse_hex_color(&text)
        {
            picker_patch(
                ctx,
                node,
                "value",
                Value::String(format_hex_color(nr, ng, nb)),
            );
        }
    });
    let mut options = picker_options(ctx, node, "options");
    if options.is_empty() {
        options = COLOR_PRESETS.iter().map(|s| (*s).to_owned()).collect();
    }
    ui.horizontal_wrapped(|ui| {
        for preset in &options {
            if let Some((pr, pg, pb)) = parse_hex_color(preset) {
                let (rect, resp) = ui.allocate_exact_size(vec2(24.0, 24.0), egui::Sense::click());
                ui.painter()
                    .rect_filled(rect, 3.0, Color32::from_rgb(pr, pg, pb));
                if preset.eq_ignore_ascii_case(&value) {
                    ui.painter().rect_stroke(
                        rect,
                        3.0,
                        Stroke::new(2.0, ui.visuals().selection.stroke.color),
                        StrokeKind::Inside,
                    );
                }
                ui.ctx().accesskit_node_builder(resp.id, |builder| {
                    builder.set_role(accesskit::Role::Button);
                    builder.set_label(format_hex_color(pr, pg, pb));
                });
                if resp.clicked() {
                    picker_patch(
                        ctx,
                        node,
                        "value",
                        Value::String(format_hex_color(pr, pg, pb)),
                    );
                }
            }
        }
    });
    let (_, _, _, alpha) = parse_hex_color_alpha(&value).unwrap_or((r, g, b, 255));
    // HSV color wheel: hue around the circle, saturation by radius; click or
    // drag picks. Eyedropper mode samples the wheel/swatches explicitly.
    let eyedropper_id = widget_id.with("picker-eyedropper");
    let eyedropper: bool = ui
        .ctx()
        .data(|d| d.get_temp(eyedropper_id))
        .unwrap_or(false);
    ui.horizontal(|ui| {
        if themed_button(
            ui,
            ctx.compiled_theme.as_deref_mut(),
            if eyedropper {
                "Eyedropper: on"
            } else {
                "Eyedropper"
            },
            eyedropper,
            true,
        )
        .clicked()
        {
            ui.ctx()
                .data_mut(|d| d.insert_temp(eyedropper_id, !eyedropper));
        }
        ui.label(egui::RichText::new("HSV wheel").small());
    });
    {
        let size = 120.0;
        let (rect, resp) = ui.allocate_exact_size(vec2(size, size), egui::Sense::click_and_drag());
        let center = rect.center();
        let radius = size / 2.0 - 2.0;
        for ring in 0..10 {
            let rr = radius * (ring as f32 + 0.5) / 10.0;
            for seg in 0..48 {
                let hue = seg as f32 / 48.0 * 360.0;
                let (wr, wg, wb) = hsv_to_rgb(hue, (ring as f32 + 0.5) / 10.0, 1.0);
                let angle = hue.to_radians();
                let pos = egui::pos2(center.x + rr * angle.cos(), center.y + rr * angle.sin());
                ui.painter()
                    .circle_filled(pos, radius / 10.0 + 1.0, Color32::from_rgb(wr, wg, wb));
            }
        }
        let (hue, sat, val) = rgb_to_hsv(r, g, b);
        let marker = egui::pos2(
            center.x + radius * sat * hue.to_radians().cos(),
            center.y + radius * sat * hue.to_radians().sin(),
        );
        ui.painter()
            .circle_stroke(marker, 5.0, Stroke::new(2.0, Color32::WHITE));
        ui.ctx().accesskit_node_builder(resp.id, |builder| {
            builder.set_role(accesskit::Role::Slider);
            builder.set_label(format!(
                "HSV color wheel, hue {hue:.0}, saturation {sat:.2}, value {val:.2}"
            ));
        });
        if (resp.clicked() || resp.dragged())
            && let Some(pos) = resp.interact_pointer_pos()
        {
            let dx = pos.x - center.x;
            let dy = pos.y - center.y;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= radius {
                let picked_hue = dy.atan2(dx).to_degrees().rem_euclid(360.0);
                let picked_sat = (dist / radius).clamp(0.0, 1.0);
                let (nr, ng, nb) = hsv_to_rgb(picked_hue, picked_sat, val.max(0.05));
                picker_patch(
                    ctx,
                    node,
                    "value",
                    Value::String(format_hex_color_alpha(nr, ng, nb, alpha)),
                );
                if eyedropper {
                    ui.ctx().data_mut(|d| d.insert_temp(eyedropper_id, false));
                }
            }
        }
        // Value (brightness) slider completes HSV.
        ui.horizontal(|ui| {
            ui.label("Value");
            let mut norm = val;
            let before = norm;
            let resp = themed_slider(
                ui,
                ctx.compiled_theme.as_deref_mut(),
                widget_id.with("picker-hsv-value"),
                &mut norm,
                "Value",
                vec2(150.0, 22.0),
            );
            if resp.changed() || (norm - before).abs() > f32::EPSILON {
                let (nr, ng, nb) = hsv_to_rgb(hue, sat, norm.clamp(0.0, 1.0));
                picker_patch(
                    ctx,
                    node,
                    "value",
                    Value::String(format_hex_color_alpha(nr, ng, nb, alpha)),
                );
            }
        });
    }
    // Alpha channel.
    ui.horizontal(|ui| {
        ui.label("Alpha");
        let mut norm = f32::from(alpha) / 255.0;
        let before = norm;
        let resp = themed_slider(
            ui,
            ctx.compiled_theme.as_deref_mut(),
            widget_id.with("picker-alpha"),
            &mut norm,
            "Alpha",
            vec2(150.0, 22.0),
        );
        ui.label(format!("{alpha}"));
        if resp.changed() || (norm - before).abs() > f32::EPSILON {
            let na = (norm.clamp(0.0, 1.0) * 255.0).round() as u8;
            picker_patch(ctx, node, "alpha", json!(na));
            picker_patch(
                ctx,
                node,
                "value",
                Value::String(format_hex_color_alpha(r, g, b, na)),
            );
        }
    });
    for (index, (name, channel)) in [("Red", r), ("Green", g), ("Blue", b)]
        .into_iter()
        .enumerate()
    {
        ui.horizontal(|ui| {
            ui.label(name);
            let mut norm = f32::from(channel) / 255.0;
            let before = norm;
            let resp = themed_slider(
                ui,
                ctx.compiled_theme.as_deref_mut(),
                widget_id.with(("picker-color", index)),
                &mut norm,
                name,
                vec2(150.0, 22.0),
            );
            if resp.changed() || (norm - before).abs() > f32::EPSILON {
                let mut rgb = [r, g, b];
                rgb[index] = (norm.clamp(0.0, 1.0) * 255.0).round() as u8;
                picker_patch(
                    ctx,
                    node,
                    "value",
                    Value::String(format_hex_color(rgb[0], rgb[1], rgb[2])),
                );
            }
        });
    }
}

const GRADIENT_PRESETS: [(&str, [&str; 2]); 4] = [
    ("Sunset", ["#FB8C00", "#D81B60"]),
    ("Ocean", ["#00ACC1", "#1E88E5"]),
    ("Forest", ["#43A047", "#FDD835"]),
    ("Mono", ["#000000", "#FFFFFF"]),
];

fn render_gradient_picker(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    widget_id: Id,
) {
    picker_header(ui, ctx, node, "Gradient");
    let stops = picker_options(ctx, node, "stops");
    let colors: Vec<(u8, u8, u8)> = stops.iter().filter_map(|s| parse_hex_color(s)).collect();
    let stop_positions: Vec<f64> = resolved_prop(ctx, node, "stop_positions")
        .as_array()
        .map(|arr| arr.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_default();
    let angle_deg = prop_f64(ctx, node, "angle", 0.0).clamp(0.0, 360.0);
    // Accurate angled preview: strips perpendicular to the gradient axis,
    // colored by interpolating stops at their individual positions.
    let (rect, _) = ui.allocate_exact_size(
        vec2(ui.available_width().clamp(160.0, 320.0), 28.0),
        egui::Sense::hover(),
    );
    if colors.len() >= 2 {
        let positions: Vec<f32> = (0..colors.len())
            .map(|i| {
                stop_positions
                    .get(i)
                    .map(|v| (*v as f32).clamp(0.0, 1.0))
                    .unwrap_or(i as f32 / (colors.len() - 1) as f32)
            })
            .collect();
        let color_at = |t: f32| -> Color32 {
            if t <= positions[0] {
                let (r, g, b) = colors[0];
                return Color32::from_rgb(r, g, b);
            }
            for i in 0..colors.len() - 1 {
                if t <= positions[i + 1] {
                    let span = (positions[i + 1] - positions[i]).max(f32::EPSILON);
                    let frac = ((t - positions[i]) / span).clamp(0.0, 1.0);
                    let (a, b) = (colors[i], colors[i + 1]);
                    let mix = |x: u8, y: u8| {
                        (f32::from(x) + (f32::from(y) - f32::from(x)) * frac).round() as u8
                    };
                    return Color32::from_rgb(mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2));
                }
            }
            let (r, g, b) = colors[colors.len() - 1];
            Color32::from_rgb(r, g, b)
        };
        let theta = (angle_deg as f32).to_radians();
        let dir = vec2(theta.cos(), theta.sin());
        let perp = vec2(-dir.y, dir.x);
        let center = rect.center();
        let extent = (rect.width() * dir.x.abs() + rect.height() * dir.y.abs()) / 2.0;
        let perp_extent = (rect.width() * perp.x.abs() + rect.height() * perp.y.abs()) / 2.0 + 2.0;
        let segments = 64;
        for i in 0..segments {
            let t = i as f32 / (segments - 1) as f32;
            let offset = (t - 0.5) * 2.0 * extent;
            let mid = center + dir * offset;
            ui.painter().line_segment(
                [mid - perp * perp_extent, mid + perp * perp_extent],
                Stroke::new(2.0 * extent / segments as f32 + 1.0, color_at(t)),
            );
        }
        ui.painter().rect_stroke(
            rect,
            3.0,
            Stroke::new(1.0, ui.visuals().text_color()),
            StrokeKind::Inside,
        );
    } else {
        ui.painter()
            .rect_filled(rect, 3.0, ui.visuals().extreme_bg_color);
        ui.label(egui::RichText::new("Pick a gradient preset").small());
    }
    ui.horizontal_wrapped(|ui| {
        for (name, preset) in GRADIENT_PRESETS {
            let selected = stops.len() == 2
                && stops[0].eq_ignore_ascii_case(preset[0])
                && stops[1].eq_ignore_ascii_case(preset[1]);
            if themed_button(ui, ctx.compiled_theme.as_deref_mut(), name, selected, true).clicked()
            {
                picker_patch(
                    ctx,
                    node,
                    "stops",
                    Value::Array(
                        preset
                            .iter()
                            .map(|s| Value::String((*s).to_owned()))
                            .collect(),
                    ),
                );
            }
        }
    });
    ui.horizontal(|ui| {
        ui.label("Angle");
        let angle = prop_f64(ctx, node, "angle", 0.0).clamp(0.0, 360.0);
        let mut norm = (angle / 360.0) as f32;
        let before = norm;
        let resp = themed_slider(
            ui,
            ctx.compiled_theme.as_deref_mut(),
            widget_id.with("picker-gradient-angle"),
            &mut norm,
            "Angle",
            vec2(150.0, 22.0),
        );
        ui.label(format!("{angle:.0}°"));
        if resp.changed() || (norm - before).abs() > f32::EPSILON {
            picker_patch(ctx, node, "angle", json!((f64::from(norm) * 360.0).round()));
        }
    });
    render_gradient_stop_positions(ui, ctx, node, widget_id, colors.len());
}

fn render_gradient_stop_positions(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    widget_id: Id,
    stop_count: usize,
) {
    if stop_count < 2 {
        return;
    }
    let existing: Vec<f64> = resolved_prop(ctx, node, "stop_positions")
        .as_array()
        .map(|arr| arr.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_default();
    let mut positions: Vec<f64> = (0..stop_count)
        .map(|i| {
            existing
                .get(i)
                .copied()
                .unwrap_or(i as f64 / (stop_count - 1) as f64)
                .clamp(0.0, 1.0)
        })
        .collect();
    for index in 0..stop_count {
        ui.horizontal(|ui| {
            ui.label(format!("Stop {} position", index + 1));
            let mut norm = positions[index] as f32;
            let before = norm;
            let resp = themed_slider(
                ui,
                ctx.compiled_theme.as_deref_mut(),
                widget_id.with(("picker-gradient-stop", index)),
                &mut norm,
                "Stop position",
                vec2(130.0, 22.0),
            );
            ui.label(format!("{:.0}%", positions[index] * 100.0));
            if resp.changed() || (norm - before).abs() > f32::EPSILON {
                positions[index] = f64::from(norm.clamp(0.0, 1.0));
                positions.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
                picker_patch(
                    ctx,
                    node,
                    "stop_positions",
                    Value::Array(positions.iter().map(|v| json!(v)).collect()),
                );
            }
        });
    }
}

fn render_font_picker(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    widget_id: Id,
) {
    picker_header(ui, ctx, node, "Font");
    let value = prop_str(ctx, node, "value");
    let mut options = picker_options(ctx, node, "options");
    if options.is_empty() {
        // Enumerate families actually loaded in egui (host-registered system
        // fonts included); OS-level enumeration beyond loaded families is a
        // host responsibility, stated in SUMMARY.
        options = ui.ctx().fonts(|fonts| {
            fonts
                .families()
                .iter()
                .map(|family| match family {
                    egui::FontFamily::Proportional => "Sans".to_owned(),
                    egui::FontFamily::Monospace => "Monospace".to_owned(),
                    egui::FontFamily::Name(name) => name.to_string(),
                })
                .collect::<Vec<_>>()
        });
        for extra in ["Serif", "Condensed", "Display"] {
            if !options.iter().any(|o| o == extra) {
                options.push(extra.to_owned());
            }
        }
    }
    if let Some(chosen) = picker_dropdown(ui, ctx, node, widget_id, "picker-font", &value, &options)
    {
        picker_patch(ctx, node, "value", Value::String(chosen));
    }
    let size = prop_f64(ctx, node, "size", 14.0).clamp(6.0, 128.0);
    ui.horizontal(|ui| {
        ui.label("Size");
        let mut norm = ((size - 6.0) / 122.0) as f32;
        let before = norm;
        let resp = themed_slider(
            ui,
            ctx.compiled_theme.as_deref_mut(),
            widget_id.with("picker-font-size"),
            &mut norm,
            "Size",
            vec2(150.0, 22.0),
        );
        ui.label(format!("{size:.0}"));
        if resp.changed() || (norm - before).abs() > f32::EPSILON {
            picker_patch(
                ctx,
                node,
                "size",
                json!((6.0 + f64::from(norm) * 122.0).round()),
            );
        }
    });
    let weight = prop_str(ctx, node, "weight");
    let weights = vec!["normal".to_owned(), "bold".to_owned()];
    if let Some(chosen) = picker_dropdown(
        ui,
        ctx,
        node,
        widget_id,
        "picker-font-weight",
        &weight,
        &weights,
    ) {
        picker_patch(ctx, node, "weight", Value::String(chosen));
    }
    // Preview renders in the selected family when it is loaded in egui.
    let family = match value.as_str() {
        "" | "Sans" => egui::FontFamily::Proportional,
        "Monospace" => egui::FontFamily::Monospace,
        name => egui::FontFamily::Name(name.into()),
    };
    let preview = egui::RichText::new(if value.is_empty() {
        "AaBbCc 123"
    } else {
        value.as_str()
    })
    .font(egui::FontId::new(size as f32, family));
    ui.label(if weight == "bold" {
        preview.strong()
    } else {
        preview
    });
}

fn render_glyph_picker(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    fallback: &str,
    defaults: &[&str],
) {
    picker_header(ui, ctx, node, fallback);
    let value = prop_str(ctx, node, "value");
    let mut options = picker_options(ctx, node, "options");
    if options.is_empty() {
        options = defaults.iter().map(|s| (*s).to_owned()).collect();
    }
    // Catalog search filter (host catalogs can be large; bounded display).
    let search_id = ui.scope_id().with(("glyph-search", node.id.as_str()));
    let mut search: String = ui.ctx().data(|d| d.get_temp(search_id)).unwrap_or_default();
    ui.horizontal(|ui| {
        ui.label("Search");
        let resp = ui.add(
            egui::TextEdit::singleline(&mut search)
                .desired_width(140.0)
                .hint_text("filter"),
        );
        if resp.changed() {
            ui.ctx()
                .data_mut(|d| d.insert_temp(search_id, search.clone()));
        }
    });
    let needle = search.trim().to_lowercase();
    let filtered: Vec<&String> = options
        .iter()
        .filter(|o| needle.is_empty() || o.to_lowercase().contains(&needle))
        .take(256)
        .collect();
    if filtered.is_empty() {
        ui.label(egui::RichText::new("No matches").small());
    }
    // Skin-tone variants for emoji that accept a modifier.
    if fallback == "Emoji" {
        ui.horizontal(|ui| {
            ui.label("Skin tone");
            for tone in [
                "",
                "\u{1F3FB}",
                "\u{1F3FC}",
                "\u{1F3FD}",
                "\u{1F3FE}",
                "\u{1F3FF}",
            ] {
                let label = if tone.is_empty() {
                    "Default".to_owned()
                } else {
                    format!("👍{tone}")
                };
                if themed_button(ui, ctx.compiled_theme.as_deref_mut(), &label, false, true)
                    .clicked()
                    && !value.is_empty()
                {
                    let base: String = value
                        .chars()
                        .filter(|c| !('\u{1F3FB}'..='\u{1F3FF}').contains(c))
                        .collect();
                    picker_patch(ctx, node, "value", Value::String(format!("{base}{tone}")));
                }
            }
        });
    }
    ui.horizontal_wrapped(|ui| {
        for option in filtered {
            let resp = themed_button(
                ui,
                ctx.compiled_theme.as_deref_mut(),
                option,
                option == &value,
                true,
            );
            ui.ctx().accesskit_node_builder(resp.id, |builder| {
                builder.set_label(option.clone());
            });
            if resp.clicked() {
                picker_patch(ctx, node, "value", Value::String(option.clone()));
            }
        }
    });
}

#[derive(Clone, Debug, Default)]
struct ChooserListing {
    directory: String,
    entries: Vec<(String, bool)>, // (name, is_dir)
    error: Option<String>,
    truncated: bool,
}

/// Bounded, non-recursive, read-only listing of one directory. At most
/// `max_entries` (capped) names are kept; errors surface as a state.
fn list_directory_bounded(directory: &str, max_entries: usize) -> ChooserListing {
    let cap = max_entries.clamp(1, PICKER_MAX_ENTRIES_CAP);
    let mut listing = ChooserListing {
        directory: directory.to_owned(),
        ..Default::default()
    };
    match std::fs::read_dir(directory) {
        Ok(read) => {
            for entry in read {
                match entry {
                    Ok(entry) => {
                        if listing.entries.len() >= cap {
                            listing.truncated = true;
                            break;
                        }
                        let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false);
                        listing
                            .entries
                            .push((entry.file_name().to_string_lossy().into_owned(), is_dir));
                    }
                    Err(error) => {
                        listing.error = Some(error.to_string());
                        break;
                    }
                }
            }
            listing.entries.sort_by(|a, b| {
                b.1.cmp(&a.1)
                    .then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
            });
        }
        Err(error) => listing.error = Some(error.to_string()),
    }
    listing
}

fn join_chooser_path(directory: &str, name: &str) -> String {
    if directory.is_empty() || directory == "." {
        name.to_owned()
    } else {
        format!("{}/{}", directory.trim_end_matches('/'), name)
    }
}

fn render_chooser(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    widget_id: Id,
    directories_only: bool,
) {
    picker_header(
        ui,
        ctx,
        node,
        if directories_only {
            "Directory"
        } else {
            "File"
        },
    );
    let value = prop_str(ctx, node, "value");
    if !value.is_empty() {
        ui.label(egui::RichText::new(&value).small());
    }
    // Current directory: bound prop wins, then temp navigation state.
    let nav_id = widget_id.with("picker-chooser-dir");
    let bound_dir = prop_str(ctx, node, "directory");
    let temp_dir: Option<String> = ui.ctx().data(|d| d.get_temp::<String>(nav_id));
    let directory = temp_dir.unwrap_or_else(|| {
        if bound_dir.is_empty() {
            ".".to_owned()
        } else {
            bound_dir
        }
    });
    let max_entries = prop_f64(ctx, node, "max_entries", 200.0)
        .round()
        .clamp(1.0, PICKER_MAX_ENTRIES_CAP as f64) as usize;

    // Host-supplied entries (deterministic, no filesystem access) win over a
    // live listing. Entry names ending in '/' are directories.
    let supplied = picker_options(ctx, node, "entries");
    let listing = if !supplied.is_empty() {
        let mut entries: Vec<(String, bool)> = supplied
            .iter()
            .take(max_entries)
            .map(|name| (name.trim_end_matches('/').to_owned(), name.ends_with('/')))
            .collect();
        entries.sort_by(|a, b| {
            b.1.cmp(&a.1)
                .then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
        });
        ChooserListing {
            directory: directory.clone(),
            truncated: supplied.len() > max_entries,
            entries,
            error: None,
        }
    } else {
        // Cache the listing in temp memory; only Refresh re-reads the
        // directory, so rendering never rescans the filesystem per frame.
        let cache_id = widget_id.with("picker-chooser-cache");
        let cached: Option<ChooserListing> =
            ui.ctx().data(|d| d.get_temp::<ChooserListing>(cache_id));
        match cached {
            Some(listing) if listing.directory == directory => listing,
            _ => {
                let listing = list_directory_bounded(&directory, max_entries);
                ui.ctx()
                    .data_mut(|d| d.insert_temp(cache_id, listing.clone()));
                listing
            }
        }
    };

    let extensions: Vec<String> = picker_options(ctx, node, "extensions")
        .iter()
        .map(|e| e.trim_start_matches('.').to_lowercase())
        .collect();
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(&directory).small().strong());
        if themed_button(
            ui,
            ctx.compiled_theme.as_deref_mut(),
            "Refresh",
            false,
            true,
        )
        .clicked()
        {
            let cache_id = widget_id.with("picker-chooser-cache");
            ui.ctx().data_mut(|d| d.remove::<ChooserListing>(cache_id));
        }
        if directory != "."
            && directory != "/"
            && themed_button(ui, ctx.compiled_theme.as_deref_mut(), "Up", false, true).clicked()
        {
            let parent = std::path::Path::new(&directory)
                .parent()
                .map(|p| p.to_string_lossy().into_owned())
                .filter(|p| !p.is_empty())
                .unwrap_or_else(|| ".".to_owned());
            ui.ctx().data_mut(|d| d.insert_temp(nav_id, parent.clone()));
            picker_patch(ctx, node, "directory", Value::String(parent));
        }
    });
    if let Some(error) = &listing.error {
        ui.label(egui::RichText::new(format!("Cannot list directory: {error}")).small());
        return;
    }
    if directories_only
        && themed_button(
            ui,
            ctx.compiled_theme.as_deref_mut(),
            "Select this directory",
            value == directory,
            true,
        )
        .clicked()
    {
        picker_patch(ctx, node, "value", Value::String(directory.clone()));
    }
    egui::ScrollArea::vertical()
        .id_salt(widget_id.with("picker-chooser-scroll"))
        .max_height(220.0)
        .show(ui, |ui| {
            ui.vertical(|ui| {
                for (name, is_dir) in &listing.entries {
                    if directories_only && !is_dir {
                        continue;
                    }
                    if !is_dir && !extensions.is_empty() {
                        let ext = name.rsplit('.').next().unwrap_or("").to_lowercase();
                        if !extensions.contains(&ext) {
                            continue;
                        }
                    }
                    let path = join_chooser_path(&directory, name);
                    let label = if *is_dir {
                        format!("{name}/")
                    } else {
                        name.clone()
                    };
                    let resp = themed_button(
                        ui,
                        ctx.compiled_theme.as_deref_mut(),
                        &label,
                        path == value,
                        true,
                    );
                    ui.ctx().accesskit_node_builder(resp.id, |builder| {
                        builder.set_label(label.clone());
                    });
                    if resp.clicked() {
                        if *is_dir {
                            ui.ctx().data_mut(|d| d.insert_temp(nav_id, path.clone()));
                            picker_patch(ctx, node, "directory", Value::String(path));
                        } else {
                            picker_patch(ctx, node, "value", Value::String(path));
                        }
                    }
                }
            });
        });
    if listing.truncated {
        ui.label(
            egui::RichText::new(format!("Listing truncated at {max_entries} entries")).small(),
        );
    }
}

// ---------------------------------------------------------------------------
// Completeness helpers (named-example completions): HSV/alpha/eyedropper,
// gradient stop positions + angled preview, localized calendar, formula
// evaluation, rich-text rendering, menu mnemonics.
// ---------------------------------------------------------------------------

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> (u8, u8, u8) {
    let h = h.rem_euclid(360.0) / 60.0;
    let c = v * s;
    let x = c * (1.0 - (h % 2.0 - 1.0).abs());
    let m = v - c;
    let (r, g, b) = match h as i32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    (
        ((r + m) * 255.0).round() as u8,
        ((g + m) * 255.0).round() as u8,
        ((b + m) * 255.0).round() as u8,
    )
}

fn rgb_to_hsv(r: u8, g: u8, b: u8) -> (f32, f32, f32) {
    let (r, g, b) = (
        f32::from(r) / 255.0,
        f32::from(g) / 255.0,
        f32::from(b) / 255.0,
    );
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        60.0 * (((g - b) / d) % 6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    (
        h.rem_euclid(360.0),
        if max == 0.0 { 0.0 } else { d / max },
        max,
    )
}

/// Parse `#RRGGBB` or `#RRGGBBAA`.
fn parse_hex_color_alpha(value: &str) -> Option<(u8, u8, u8, u8)> {
    let hex = value.trim().strip_prefix('#')?;
    if hex.len() == 6 {
        let (r, g, b) = parse_hex_color(value)?;
        Some((r, g, b, 255))
    } else if hex.len() == 8 {
        Some((
            u8::from_str_radix(&hex[0..2], 16).ok()?,
            u8::from_str_radix(&hex[2..4], 16).ok()?,
            u8::from_str_radix(&hex[4..6], 16).ok()?,
            u8::from_str_radix(&hex[6..8], 16).ok()?,
        ))
    } else {
        None
    }
}

fn format_hex_color_alpha(r: u8, g: u8, b: u8, a: u8) -> String {
    if a == 255 {
        format_hex_color(r, g, b)
    } else {
        format!("#{r:02X}{g:02X}{b:02X}{a:02X}")
    }
}

fn localized_month_names(locale: &str) -> [&'static str; 12] {
    match locale.split(['-', '_']).next().unwrap_or("en") {
        "es" => [
            "enero",
            "febrero",
            "marzo",
            "abril",
            "mayo",
            "junio",
            "julio",
            "agosto",
            "septiembre",
            "octubre",
            "noviembre",
            "diciembre",
        ],
        "fr" => [
            "janvier",
            "février",
            "mars",
            "avril",
            "mai",
            "juin",
            "juillet",
            "août",
            "septembre",
            "octobre",
            "novembre",
            "décembre",
        ],
        "de" => [
            "Januar",
            "Februar",
            "März",
            "April",
            "Mai",
            "Juni",
            "Juli",
            "August",
            "September",
            "Oktober",
            "November",
            "Dezember",
        ],
        "pt" => [
            "janeiro",
            "fevereiro",
            "março",
            "abril",
            "maio",
            "junho",
            "julho",
            "agosto",
            "setembro",
            "outubro",
            "novembro",
            "dezembro",
        ],
        "it" => [
            "gennaio",
            "febbraio",
            "marzo",
            "aprile",
            "maggio",
            "giugno",
            "luglio",
            "agosto",
            "settembre",
            "ottobre",
            "novembre",
            "dicembre",
        ],
        "nl" => [
            "januari",
            "februari",
            "maart",
            "april",
            "mei",
            "juni",
            "juli",
            "augustus",
            "september",
            "oktober",
            "november",
            "december",
        ],
        _ => MONTH_NAMES,
    }
}

fn localized_weekday_names(locale: &str) -> [&'static str; 7] {
    // Monday-first.
    match locale.split(['-', '_']).next().unwrap_or("en") {
        "es" => ["lu", "ma", "mi", "ju", "vi", "sá", "do"],
        "fr" => ["lu", "ma", "me", "je", "ve", "sa", "di"],
        "de" => ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"],
        "pt" => ["seg", "ter", "qua", "qui", "sex", "sáb", "dom"],
        "it" => ["lun", "mar", "mer", "gio", "ven", "sab", "dom"],
        "nl" => ["ma", "di", "wo", "do", "vr", "za", "zo"],
        _ => ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"],
    }
}

/// Split a menu label on its `&` mnemonic marker: `"&File"` -> ("File", 'F'),
/// `"Save && Close"` -> ("Save & Close", None).
fn mnemonic_label(label: &str) -> (String, Option<char>) {
    let mut out = String::new();
    let mut mnemonic = None;
    let mut chars = label.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '&' {
            match chars.next() {
                Some('&') => out.push('&'),
                Some(next) => {
                    if mnemonic.is_none() {
                        mnemonic = Some(next.to_ascii_lowercase());
                    }
                    out.push(next);
                }
                None => out.push('&'),
            }
        } else {
            out.push(c);
        }
    }
    (out, mnemonic)
}

fn mnemonic_key_pressed(ui: &Ui, mnemonic: Option<char>) -> bool {
    let Some(ch) = mnemonic else { return false };
    ui.input(|input| {
        input.events.iter().any(|event| match event {
            egui::Event::Key {
                key,
                pressed: true,
                modifiers,
                ..
            } => modifiers.alt && format!("{key:?}").to_lowercase() == ch.to_string(),
            _ => false,
        })
    })
}

/// Built-in formula evaluation: arithmetic, parentheses, ^, %, unary minus,
/// SUM/AVG/MIN/MAX/ABS/SQRT/ROUND, cell refs (A1) and ranges (A1:A3) resolved
/// from `variables` entries of the form `A1=5`. Returns None on any error.
fn evaluate_formula(formula: &str, variables: &[String]) -> Option<f64> {
    let expr = formula.trim().strip_prefix('=')?;
    let mut vars = std::collections::BTreeMap::new();
    for entry in variables {
        if let Some((name, value)) = entry.split_once('=')
            && let Ok(v) = value.trim().parse::<f64>()
        {
            vars.insert(name.trim().to_uppercase(), v);
        }
    }
    struct Parser<'a> {
        chars: Vec<char>,
        pos: usize,
        vars: &'a std::collections::BTreeMap<String, f64>,
    }
    impl Parser<'_> {
        fn peek(&self) -> Option<char> {
            self.chars.get(self.pos).copied()
        }
        fn bump(&mut self) -> Option<char> {
            let c = self.peek();
            if c.is_some() {
                self.pos += 1;
            }
            c
        }
        fn skip_ws(&mut self) {
            while self.peek().is_some_and(|c| c.is_whitespace()) {
                self.pos += 1;
            }
        }
        fn expr(&mut self) -> Option<f64> {
            let mut value = self.term()?;
            loop {
                self.skip_ws();
                match self.peek() {
                    Some('+') => {
                        self.bump();
                        value += self.term()?;
                    }
                    Some('-') => {
                        self.bump();
                        value -= self.term()?;
                    }
                    _ => return Some(value),
                }
            }
        }
        fn term(&mut self) -> Option<f64> {
            let mut value = self.power()?;
            loop {
                self.skip_ws();
                match self.peek() {
                    Some('*') => {
                        self.bump();
                        value *= self.power()?;
                    }
                    Some('/') => {
                        self.bump();
                        let d = self.power()?;
                        if d == 0.0 {
                            return None;
                        }
                        value /= d;
                    }
                    Some('%') => {
                        self.bump();
                        let d = self.power()?;
                        if d == 0.0 {
                            return None;
                        }
                        value %= d;
                    }
                    _ => return Some(value),
                }
            }
        }
        fn power(&mut self) -> Option<f64> {
            let base = self.atom()?;
            self.skip_ws();
            if self.peek() == Some('^') {
                self.bump();
                Some(base.powf(self.power()?))
            } else {
                Some(base)
            }
        }
        fn cell_value(&self, name: &str) -> Option<f64> {
            self.vars.get(name).copied()
        }
        fn range_values(&self, from: &str, to: &str) -> Option<Vec<f64>> {
            let parse = |s: &str| -> Option<(u32, u32)> {
                let split = s.find(|c: char| c.is_ascii_digit())?;
                let col = s[..split]
                    .chars()
                    .fold(0u32, |a, c| a * 26 + (c as u32 - 'A' as u32 + 1));
                Some((col, s[split..].parse().ok()?))
            };
            let (c1, r1) = parse(from)?;
            let (c2, r2) = parse(to)?;
            let mut out = Vec::new();
            for col in c1.min(c2)..=c1.max(c2) {
                for row in r1.min(r2)..=r1.max(r2) {
                    let mut name = String::new();
                    let mut c = col;
                    while c > 0 {
                        c -= 1;
                        name.insert(0, char::from(b'A' + (c % 26) as u8));
                        c /= 26;
                    }
                    out.push(self.cell_value(&format!("{name}{row}"))?);
                }
            }
            Some(out)
        }
        fn atom(&mut self) -> Option<f64> {
            self.skip_ws();
            match self.peek()? {
                '-' => {
                    self.bump();
                    Some(-self.atom()?)
                }
                '+' => {
                    self.bump();
                    self.atom()
                }
                '(' => {
                    self.bump();
                    let v = self.expr()?;
                    self.skip_ws();
                    (self.bump() == Some(')')).then_some(v)
                }
                c if c.is_ascii_digit() || c == '.' => {
                    let start = self.pos;
                    while self.peek().is_some_and(|c| c.is_ascii_digit() || c == '.') {
                        self.bump();
                    }
                    self.chars[start..self.pos]
                        .iter()
                        .collect::<String>()
                        .parse()
                        .ok()
                }
                c if c.is_ascii_alphabetic() => {
                    let start = self.pos;
                    while self.peek().is_some_and(|c| c.is_ascii_alphanumeric()) {
                        self.bump();
                    }
                    let name: String = self.chars[start..self.pos]
                        .iter()
                        .collect::<String>()
                        .to_uppercase();
                    self.skip_ws();
                    if self.peek() == Some('(') {
                        self.bump();
                        let mut args = Vec::new();
                        loop {
                            self.skip_ws();
                            // Range argument A1:A3
                            let save = self.pos;
                            if self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
                                let s2 = self.pos;
                                while self.peek().is_some_and(|c| c.is_ascii_alphanumeric()) {
                                    self.bump();
                                }
                                let first: String = self.chars[s2..self.pos]
                                    .iter()
                                    .collect::<String>()
                                    .to_uppercase();
                                if self.peek() == Some(':') {
                                    self.bump();
                                    let s3 = self.pos;
                                    while self.peek().is_some_and(|c| c.is_ascii_alphanumeric()) {
                                        self.bump();
                                    }
                                    let second: String = self.chars[s3..self.pos]
                                        .iter()
                                        .collect::<String>()
                                        .to_uppercase();
                                    args.extend(self.range_values(&first, &second)?);
                                } else {
                                    self.pos = save;
                                    args.push(self.expr()?);
                                }
                            } else {
                                args.push(self.expr()?);
                            }
                            self.skip_ws();
                            match self.bump() {
                                Some(',') => continue,
                                Some(')') => break,
                                _ => return None,
                            }
                        }
                        match name.as_str() {
                            "SUM" => Some(args.iter().sum()),
                            "AVG" | "AVERAGE" => (!args.is_empty())
                                .then(|| args.iter().sum::<f64>() / args.len() as f64),
                            "MIN" => args.iter().copied().reduce(f64::min),
                            "MAX" => args.iter().copied().reduce(f64::max),
                            "ABS" => args.first().map(|v| v.abs()),
                            "SQRT" => args.first().and_then(|v| (*v >= 0.0).then(|| v.sqrt())),
                            "ROUND" => args.first().map(|v| v.round()),
                            "COUNT" => Some(args.len() as f64),
                            _ => None,
                        }
                    } else {
                        self.cell_value(&name)
                    }
                }
                _ => None,
            }
        }
    }
    let mut parser = Parser {
        chars: expr.chars().collect(),
        pos: 0,
        vars: &vars,
    };
    let value = parser.expr()?;
    parser.skip_ws();
    (parser.pos == parser.chars.len()).then_some(value)
}

/// Render rich text with **bold**, *italic*, __underline__ markup as real
/// formatted spans (not plain text).
fn render_rich_text(
    ui: &mut Ui,
    text: &str,
    base_bold: bool,
    base_italic: bool,
    base_underline: bool,
) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        let mut bold = base_bold;
        let mut italic = base_italic;
        let mut underline = base_underline;
        let mut rest = text;
        while !rest.is_empty() {
            let (marker, len) = if rest.starts_with("**") {
                (Some("bold"), 2)
            } else if rest.starts_with("__") {
                (Some("underline"), 2)
            } else if rest.starts_with('*') {
                (Some("italic"), 1)
            } else {
                (None, 0)
            };
            if let Some(kind) = marker {
                match kind {
                    "bold" => bold = !bold,
                    "underline" => underline = !underline,
                    _ => italic = !italic,
                }
                rest = &rest[len..];
                continue;
            }
            let next = [rest.find("**"), rest.find("__"), rest.find('*')]
                .into_iter()
                .flatten()
                .min()
                .unwrap_or(rest.len());
            let (span, tail) = rest.split_at(next.max(1).min(rest.len()));
            let mut rich = egui::RichText::new(span);
            if bold {
                rich = rich.strong();
            }
            if italic {
                rich = rich.italics();
            }
            if underline {
                rich = rich.underline();
            }
            ui.label(rich);
            rest = tail;
        }
    });
}

/// Batch 7 picker composition renderer (see module note above).
fn render_picker(
    ui: &mut Ui,
    ctx: &mut RenderTraversalCtx<'_>,
    node: &A2uiComponentNode,
    widget_id: Id,
) {
    let ucm_id = ctx
        .catalog
        .lookup_component(&node.catalog_id, &node.component_type)
        .map(|component| component.ucm_id.clone())
        .unwrap_or_default();
    let enabled = picker_enabled(ctx, node);
    ui.add_enabled_ui(enabled, |ui| {
        ui.vertical(|ui| match ucm_id.as_str() {
            "ui.date_picker" => render_date_picker(ui, ctx, node, widget_id),
            "ui.date_range_picker" => render_date_range_picker(ui, ctx, node, widget_id),
            "ui.time_picker" => render_time_picker(ui, ctx, node, widget_id),
            "ui.date_time_picker" => render_date_time_picker(ui, ctx, node, widget_id),
            "ui.color_picker" => render_color_picker(ui, ctx, node, widget_id),
            "ui.gradient_picker" => render_gradient_picker(ui, ctx, node, widget_id),
            "ui.font_picker" => render_font_picker(ui, ctx, node, widget_id),
            "ui.icon_picker" => render_glyph_picker(
                ui,
                ctx,
                node,
                "Icon",
                &["★", "●", "■", "▲", "◆", "♥", "⚙", "⌂", "✚", "☰", "⚑", "✎"],
            ),
            "ui.emoji_picker" => render_glyph_picker(
                ui,
                ctx,
                node,
                "Emoji",
                &[
                    "😀", "😂", "😍", "🤔", "👍", "👎", "❤️", "🔥", "🎉", "🚀", "🐛", "✅",
                ],
            ),
            "ui.file_chooser" => render_chooser(ui, ctx, node, widget_id, false),
            "ui.directory_chooser" => render_chooser(ui, ctx, node, widget_id, true),
            _ => {
                ui.label(unsupported_renderer_message(&ucm_id));
            }
        });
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
    fn sparkline_resolves_bound_samples_without_fabricating_history() {
        let data = json!({"history": [12, 34], "current": 34});
        assert_eq!(
            sparkline_samples(json!([{"@path": "/current"}, 22]), &data),
            vec![34.0, 22.0]
        );
        assert_eq!(sparkline_samples(json!([12, 34]), &data), vec![12.0, 34.0]);
        assert!(sparkline_samples(json!([{"@path": "/missing"}]), &data).is_empty());
        assert!(sparkline_samples(Value::Null, &data).is_empty());
        assert!(sparkline_samples(json!([null, "invalid"]), &data).is_empty());
    }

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
            assert_eq!(
                a2ui_renderer_kind(widget_id),
                Some(A2uiRendererKind::Extended),
                "{widget_id} now has extended dispatch"
            );
        }
        assert!(unsupported_renderer_message("ui.does_not_exist").contains("ui.does_not_exist"));
    }

    fn text_input_and_slider_fixture(surface_id: &str) -> (A2uiSurfaceAdapter, A2uiSurfaceState) {
        let catalog = export_doofusdock_a2ui_catalog().unwrap();
        let mut adapter = A2uiSurfaceAdapter::new(catalog, vec![]).unwrap();
        let stream = [
            json!({
                "type": "createSurface",
                "version": "1.0",
                "surface_id": surface_id,
                "title": "Text input and slider test",
                "catalog_ids": ["basic_catalog", "doofusdock_catalog"],
                "placement": { "mode": "docked" }
            })
            .to_string(),
            json!({
                "type": "updateComponents",
                "surface_id": surface_id,
                "root_id": "root",
                "components": [
                    {
                        "id": "root",
                        "catalog_id": "basic_catalog",
                        "component_type": "Column",
                        "children": ["field_single", "field_multi", "field_pass", "slider_h", "slider_v"]
                    },
                    {
                        "id": "field_single",
                        "catalog_id": "basic_catalog",
                        "component_type": "TextField",
                        "props": { "value": { "@path": "/single" }, "placeholder": "Single" }
                    },
                    {
                        "id": "field_multi",
                        "catalog_id": "basic_catalog",
                        "component_type": "TextField",
                        "props": { "value": { "@path": "/multi" }, "placeholder": "Multi", "multiline": true }
                    },
                    {
                        "id": "field_pass",
                        "catalog_id": "basic_catalog",
                        "component_type": "TextField",
                        "props": { "value": { "@path": "/secret" }, "placeholder": "Secret", "password": true }
                    },
                    {
                        "id": "slider_h",
                        "catalog_id": "basic_catalog",
                        "component_type": "Slider",
                        "props": { "label": "Gain", "value": { "@path": "/h" }, "min": 0.0, "max": 100.0 }
                    },
                    {
                        "id": "slider_v",
                        "catalog_id": "basic_catalog",
                        "component_type": "Slider",
                        "props": { "label": "Fader", "value": { "@path": "/v" }, "min": 0.0, "max": 100.0, "orientation": "vertical" }
                    }
                ]
            })
            .to_string(),
            json!({
                "type": "updateDataModel",
                "surface_id": surface_id,
                "ops": [
                    { "op": "set", "path": "/single", "value": "alpha" },
                    { "op": "set", "path": "/multi", "value": "one\ntwo" },
                    { "op": "set", "path": "/secret", "value": "hunter2" },
                    { "op": "set", "path": "/h", "value": 25.0 },
                    { "op": "set", "path": "/v", "value": 75.0 }
                ]
            })
            .to_string(),
        ]
        .join("\n");
        adapter.apply_jsonl_stream(&stream, None).unwrap();
        let surface = adapter.surface(surface_id).unwrap().clone();
        (adapter, surface)
    }

    #[test]
    fn text_input_and_slider_seeds_declare_new_properties() {
        let catalog = export_doofusdock_a2ui_catalog().unwrap();
        let text_field = catalog
            .lookup_component("basic_catalog", "TextField")
            .expect("basic catalog must carry a TextField seed");
        assert_eq!(text_field.ucm_id, "ui.text_input");
        for name in ["value", "placeholder", "multiline", "password"] {
            assert!(
                text_field.properties.contains_key(name),
                "TextField seed must declare `{name}`"
            );
        }
        let slider = catalog
            .lookup_component("basic_catalog", "Slider")
            .expect("basic catalog must carry a Slider seed");
        assert_eq!(slider.ucm_id, "ui.slider");
        assert!(
            slider.properties.contains_key("orientation"),
            "Slider seed must declare `orientation`"
        );
    }

    fn render_fixture_shapes(
        egui_ctx: &egui::Context,
        adapter: &A2uiSurfaceAdapter,
        surface: &A2uiSurfaceState,
    ) -> (A2uiRenderReport, Vec<Rect>, Vec<String>) {
        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(400.0, 600.0));
        let mut report = A2uiRenderReport::default();
        let mut out = egui_ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ui| {
                report =
                    render_a2ui_surface_with_catalog(ui, surface, adapter.catalog(), None, None);
            },
        );
        out.textures_delta.clear();
        let rects: Vec<Rect> = out
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape) => Some(shape.rect),
                _ => None,
            })
            .collect();
        let texts: Vec<String> = out
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(shape) => Some(shape.galley.job.text.clone()),
                _ => None,
            })
            .collect();
        (report, rects, texts)
    }

    #[test]
    fn text_input_and_slider_render_geometry_and_masking() {
        let egui_ctx = egui::Context::default();
        let (adapter, surface) = text_input_and_slider_fixture("text_slider_render");
        let (report, rects, texts) = render_fixture_shapes(&egui_ctx, &adapter, &surface);
        assert_eq!(report.rendered_nodes, 6, "root column plus five widgets");
        assert!(report.events.is_empty());
        // The multiline field is three lines tall; the single-line and
        // password fields stay one line tall. The ranges tolerate the
        // TextEdit frame inset; 24px vs 72px are far apart.
        assert!(
            rects
                .iter()
                .any(|rect| rect.width() > 100.0 && (rect.height() - 72.0).abs() < 12.0),
            "multiline field should paint a ~72px tall frame, got {rects:?}"
        );
        assert!(
            rects
                .iter()
                .any(|rect| rect.width() > 100.0 && (rect.height() - 24.0).abs() < 4.0),
            "single-line fields should paint a ~24px tall frame, got {rects:?}"
        );
        // `themed_slider` paints its exact allocated rect as a fallback
        // when no compiled theme is present, so these are exact.
        assert!(
            rects.iter().any(
                |rect| (rect.width() - 150.0).abs() < 1.0 && (rect.height() - 22.0).abs() < 1.0
            ),
            "horizontal slider should paint a 150x22 track, got {rects:?}"
        );
        assert!(
            rects.iter().any(
                |rect| (rect.width() - 22.0).abs() < 1.0 && (rect.height() - 150.0).abs() < 1.0
            ),
            "vertical slider should paint a 22x150 track, got {rects:?}"
        );
        assert!(
            texts.iter().any(|text| text.contains("alpha")),
            "single-line value should be painted, got {texts:?}"
        );
        assert!(
            !texts.iter().any(|text| text.contains("hunter2")),
            "password value must be masked, got {texts:?}"
        );
    }

    /// Press and release the primary pointer button at `pos`, mirroring
    /// the existing menu-bar click-test pattern. Returns the events from
    /// the press and release frames.
    fn click_pointer_at(
        egui_ctx: &egui::Context,
        adapter: &A2uiSurfaceAdapter,
        surface: &A2uiSurfaceState,
        pos: egui::Pos2,
    ) -> Vec<A2uiWidgetEvent> {
        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(400.0, 600.0));
        run_frame(
            egui_ctx,
            egui::RawInput {
                screen_rect: Some(screen),
                focused: true,
                ..Default::default()
            },
            |ui| {
                render_a2ui_surface_with_catalog(ui, surface, adapter.catalog(), None, None);
            },
        );
        let mut events = Vec::new();
        let press = egui::RawInput {
            screen_rect: Some(screen),
            focused: true,
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        };
        let mut report = A2uiRenderReport::default();
        run_frame(egui_ctx, press, |ui| {
            report = render_a2ui_surface_with_catalog(ui, surface, adapter.catalog(), None, None);
        });
        events.append(&mut report.events);
        let release = egui::RawInput {
            screen_rect: Some(screen),
            focused: true,
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        };
        run_frame(egui_ctx, release, |ui| {
            report = render_a2ui_surface_with_catalog(ui, surface, adapter.catalog(), None, None);
        });
        events.append(&mut report.events);
        events
    }

    #[test]
    fn slider_clicks_map_by_orientation() {
        let egui_ctx = egui::Context::default();
        let (adapter, surface) = text_input_and_slider_fixture("slider_orientation_clicks");
        let (_, rects, _) = render_fixture_shapes(&egui_ctx, &adapter, &surface);
        let h_track = rects
            .iter()
            .find(|rect| (rect.width() - 150.0).abs() < 1.0 && (rect.height() - 22.0).abs() < 1.0)
            .expect("horizontal slider track");
        let v_track = rects
            .iter()
            .find(|rect| (rect.width() - 22.0).abs() < 1.0 && (rect.height() - 150.0).abs() < 1.0)
            .expect("vertical slider track");
        // Horizontal: left end is the minimum, right end the maximum.
        let left = click_pointer_at(
            &egui_ctx,
            &adapter,
            &surface,
            egui::pos2(h_track.min.x + 2.0, h_track.center().y),
        );
        assert!(
            left.iter().any(|event| matches!(
                event,
                A2uiWidgetEvent::DataPatch { path, value }
                    if path == "/h" && matches!(value.as_f64(), Some(v) if v < 10.0)
            )),
            "clicking the left end of the horizontal slider should patch /h near 0, got {left:?}"
        );
        let right = click_pointer_at(
            &egui_ctx,
            &adapter,
            &surface,
            egui::pos2(h_track.max.x - 2.0, h_track.center().y),
        );
        assert!(
            right.iter().any(|event| matches!(
                event,
                A2uiWidgetEvent::DataPatch { path, value }
                    if path == "/h" && matches!(value.as_f64(), Some(v) if v > 90.0)
            )),
            "clicking the right end of the horizontal slider should patch /h near 100, got {right:?}"
        );
        // Vertical: top is the maximum, bottom the minimum — the reverse
        // of the horizontal mapping, so this only passes if `orientation`
        // is honoured.
        let top = click_pointer_at(
            &egui_ctx,
            &adapter,
            &surface,
            egui::pos2(v_track.center().x, v_track.min.y + 2.0),
        );
        assert!(
            top.iter().any(|event| matches!(
                event,
                A2uiWidgetEvent::DataPatch { path, value }
                    if path == "/v" && matches!(value.as_f64(), Some(v) if v > 90.0)
            )),
            "clicking the top of the vertical slider should patch /v near 100, got {top:?}"
        );
        let bottom = click_pointer_at(
            &egui_ctx,
            &adapter,
            &surface,
            egui::pos2(v_track.center().x, v_track.max.y - 2.0),
        );
        assert!(
            bottom.iter().any(|event| matches!(
                event,
                A2uiWidgetEvent::DataPatch { path, value }
                    if path == "/v" && matches!(value.as_f64(), Some(v) if v < 10.0)
            )),
            "clicking the bottom of the vertical slider should patch /v near 0, got {bottom:?}"
        );
    }

    #[test]
    fn text_field_typing_emits_value_patch() {
        let egui_ctx = egui::Context::default();
        let (adapter, surface) = text_input_and_slider_fixture("text_field_typing");
        let (_, rects, _) = render_fixture_shapes(&egui_ctx, &adapter, &surface);
        // The first ~24px tall wide frame is the single-line field (the
        // password field is the other one, lower down).
        let field = rects
            .iter()
            .filter(|rect| rect.width() > 100.0 && (rect.height() - 24.0).abs() < 4.0)
            .min_by(|a, b| a.min.y.partial_cmp(&b.min.y).unwrap())
            .expect("single-line text field frame");
        // Click past the end of the short value so the cursor lands at
        // the end of the text.
        let _ = click_pointer_at(&egui_ctx, &adapter, &surface, field.center());
        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(400.0, 600.0));
        let mut report = A2uiRenderReport::default();
        run_frame(
            &egui_ctx,
            egui::RawInput {
                screen_rect: Some(screen),
                focused: true,
                events: vec![egui::Event::Text("!".to_owned())],
                ..Default::default()
            },
            |ui| {
                report =
                    render_a2ui_surface_with_catalog(ui, &surface, adapter.catalog(), None, None);
            },
        );
        assert!(
            report.events.iter().any(|event| matches!(
                event,
                A2uiWidgetEvent::DataPatch { path, value }
                    if path == "/single" && value == &json!("alpha!")
            )),
            "typing into the focused field should patch /single to alpha!, got {:?}",
            report.events
        );
    }

    #[test]
    fn cuivre_widgets_have_a2ui_dispatch() {
        let catalog = export_doofusdock_a2ui_catalog().unwrap();
        for (ucm_id, component_type, expected_kind) in [
            (
                "ui.segmented_control",
                "SegmentedControl",
                A2uiRendererKind::SegmentedControl,
            ),
            ("ui.chip_filter", "ChipFilter", A2uiRendererKind::ChipFilter),
            (
                "ui.wheel_control",
                "WheelControl",
                A2uiRendererKind::WheelControl,
            ),
            ("ui.combobox", "ComboBox", A2uiRendererKind::ComboBox),
        ] {
            let component = catalog
                .lookup_component("doofusdock_catalog", component_type)
                .unwrap_or_else(|| panic!("missing A2UI component for {ucm_id}"));
            assert_eq!(component.ucm_id, ucm_id, "{ucm_id}");
            assert_eq!(a2ui_renderer_kind(ucm_id), Some(expected_kind), "{ucm_id}");
        }
    }

    fn cuivre_widgets_fixture(surface_id: &str) -> (A2uiSurfaceAdapter, A2uiSurfaceState) {
        let catalog = export_doofusdock_a2ui_catalog().unwrap();
        let mut adapter = A2uiSurfaceAdapter::new(catalog, vec![]).unwrap();
        let stream = [
            json!({
                "type": "createSurface",
                "version": "1.0",
                "surface_id": surface_id,
                "title": "Cuivre widgets test",
                "catalog_ids": ["basic_catalog", "doofusdock_catalog"],
                "placement": { "mode": "docked" }
            })
            .to_string(),
            json!({
                "type": "updateComponents",
                "surface_id": surface_id,
                "root_id": "root",
                "components": [
                    {
                        "id": "root",
                        "catalog_id": "basic_catalog",
                        "component_type": "Column",
                        "children": ["segmented", "chips", "wheel", "combo"]
                    },
                    {
                        "id": "segmented",
                        "catalog_id": "doofusdock_catalog",
                        "component_type": "SegmentedControl",
                        "props": {
                            "options": ["Off", "Amber", "Studio"],
                            "selected_index": { "@path": "/seg" }
                        }
                    },
                    {
                        "id": "chips",
                        "catalog_id": "doofusdock_catalog",
                        "component_type": "ChipFilter",
                        "props": {
                            "chips": ["Analog", "Brass", "Warm"],
                            "active_chips": { "@path": "/chips" }
                        }
                    },
                    {
                        "id": "wheel",
                        "catalog_id": "doofusdock_catalog",
                        "component_type": "WheelControl",
                        "props": {
                            "label": "MOD",
                            "value": { "@path": "/wheel" },
                            "spring_return": false
                        }
                    },
                    {
                        "id": "combo",
                        "catalog_id": "doofusdock_catalog",
                        "component_type": "ComboBox",
                        "props": {
                            "label": "Theme",
                            "options": ["CUIVRE Dark", "Obsidian"],
                            "value": { "@path": "/combo" },
                            "filter_text": ""
                        }
                    }
                ]
            })
            .to_string(),
            json!({
                "type": "updateDataModel",
                "surface_id": surface_id,
                "ops": [
                    { "op": "set", "path": "/seg", "value": 0 },
                    { "op": "set", "path": "/chips", "value": ["Analog"] },
                    { "op": "set", "path": "/wheel", "value": 0.0 },
                    { "op": "set", "path": "/combo", "value": "CUIVRE Dark" }
                ]
            })
            .to_string(),
        ]
        .join("\n");
        adapter.apply_jsonl_stream(&stream, None).unwrap();
        let surface = adapter.surface(surface_id).unwrap().clone();
        (adapter, surface)
    }

    #[test]
    fn cuivre_widgets_render_without_unsupported_placeholder() {
        let egui_ctx = egui::Context::default();
        let (adapter, surface) = cuivre_widgets_fixture("cuivre_widgets_render");
        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(400.0, 300.0));
        let mut report = A2uiRenderReport::default();
        let mut out = egui_ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ui| {
                report =
                    render_a2ui_surface_with_catalog(ui, &surface, adapter.catalog(), None, None);
            },
        );
        assert_eq!(
            report.rendered_nodes, 5,
            "root column plus the four cuivre widgets"
        );
        assert!(report.events.is_empty());
        assert!(
            !out.shapes.iter().any(|clipped| matches!(&clipped.shape,
                egui::Shape::Text(shape)
                    if shape.galley.job.text.contains("no compatible egui renderer"))),
            "A2UI must not show the unsupported-renderer placeholder for the four cuivre widgets"
        );
        assert!(
            out.shapes
                .iter()
                .any(|clipped| matches!(&clipped.shape, egui::Shape::Rect(_))),
            "cuivre widgets should paint filled rects"
        );
        out.textures_delta.clear();
    }

    fn click_at(
        egui_ctx: &egui::Context,
        adapter: &A2uiSurfaceAdapter,
        surface: &A2uiSurfaceState,
        pos: egui::Pos2,
    ) -> A2uiRenderReport {
        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(400.0, 300.0));
        run_frame(
            egui_ctx,
            egui::RawInput {
                screen_rect: Some(screen),
                focused: true,
                ..Default::default()
            },
            |ui| {
                render_a2ui_surface_with_catalog(ui, surface, adapter.catalog(), None, None);
            },
        );
        let press = egui::RawInput {
            screen_rect: Some(screen),
            focused: true,
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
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
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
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
        report
    }

    #[test]
    fn segmented_control_click_emits_selected_index_patch() {
        let egui_ctx = egui::Context::default();
        let (adapter, surface) = cuivre_widgets_fixture("cuivre_segmented_click");
        // Segmented control is the first child of the column: three options
        // across the 400px-wide surface, 26px tall, so (300, 13) lands on
        // the third option ("Studio", index 2).
        let report = click_at(&egui_ctx, &adapter, &surface, egui::pos2(300.0, 13.0));
        assert!(
            report.events.iter().any(|event| matches!(
                event,
                A2uiWidgetEvent::DataPatch { path, value }
                    if path == "/seg" && value == &json!(2)
            )),
            "clicking the third segment should patch /seg to 2, got {:?}",
            report.events
        );
    }

    #[test]
    fn chip_filter_click_emits_active_chips_patch() {
        let egui_ctx = egui::Context::default();
        let (adapter, surface) = cuivre_widgets_fixture("cuivre_chip_click");
        // First chip ("Analog") is 65.2px wide and 24px tall, in the row
        // directly below the 26px-tall segmented control; (30, 42) lands
        // inside it for any usual column item spacing. It starts active,
        // so clicking it toggles it off and the patch carries an empty list.
        let report = click_at(&egui_ctx, &adapter, &surface, egui::pos2(30.0, 42.0));
        assert!(
            report.events.iter().any(|event| matches!(
                event,
                A2uiWidgetEvent::DataPatch { path, value }
                    if path == "/chips" && value == &json!([])
            )),
            "clicking the active Analog chip should patch /chips to [], got {:?}",
            report.events
        );
    }

    #[test]
    fn partial_surface_catalog_entries_match_their_a2ui_dispatch_and_limitations() {
        use doofus_ucm::WidgetImplementationMaturity::{Implemented, Partial};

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
                "Alt+mnemonic activation",
            ),
            (
                "ui.context_menu",
                A2uiRendererKind::ContextMenu,
                "Alt+mnemonic activation",
            ),
            (
                "ui.menu_button",
                A2uiRendererKind::MenuButton,
                "nested submenus, Alt+mnemonic activation, scrolling, and keyboard navigation",
            ),
            (
                "ui.scroll_bar",
                A2uiRendererKind::Extended,
                "Real scrollbar track/thumb",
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
            assert_eq!(
                renderer.maturity,
                if ucm_id == "ui.meter" {
                    Partial
                } else {
                    Implemented
                },
                "{ucm_id}"
            );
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

    fn nested_menu_bar_fixture(surface_id: &str) -> (A2uiSurfaceAdapter, A2uiSurfaceState) {
        let catalog = export_doofusdock_a2ui_catalog().unwrap();
        let mut adapter = A2uiSurfaceAdapter::new(catalog, vec![]).unwrap();
        let stream = [
            json!({
                "type": "createSurface",
                "version": "1.0",
                "surface_id": surface_id,
                "title": "Nested menu bar test",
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
                            "enabled": true,
                            "accessible_name": "File menu"
                        },
                        "children": ["file", "edit", "disabled"]
                    },
                    {
                        "id": "file",
                        "catalog_id": "basic_catalog",
                        "component_type": "Button",
                        "props": {
                            "label": "File",
                            "action": {
                                "@call": "audio.dsp.biquad_eq",
                                "args": { "value": 1.0 }
                            }
                        },
                        "children": ["open", "recent", "save"]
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
                        "id": "recent",
                        "catalog_id": "basic_catalog",
                        "component_type": "Button",
                        "props": {
                            "label": "Recent",
                            "action": {
                                "@call": "audio.dsp.biquad_eq",
                                "args": { "value": 3.0 }
                            }
                        },
                        "children": ["recent_item", "recent_item2"]
                    },
                    {
                        "id": "recent_item",
                        "catalog_id": "basic_catalog",
                        "component_type": "Button",
                        "props": {
                            "label": "Recent Item",
                            "action": {
                                "@call": "audio.dsp.biquad_eq",
                                "args": { "value": 4.0 }
                            }
                        }
                    },
                    {
                        "id": "recent_item2",
                        "catalog_id": "basic_catalog",
                        "component_type": "Button",
                        "props": {
                            "label": "Recent Item 2",
                            "action": {
                                "@call": "audio.dsp.biquad_eq",
                                "args": { "value": 5.0 }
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
                                "args": { "value": 6.0 }
                            }
                        }
                    },
                    {
                        "id": "edit",
                        "catalog_id": "basic_catalog",
                        "component_type": "Button",
                        "props": {
                            "label": "Edit",
                            "action": {
                                "@call": "audio.dsp.biquad_eq",
                                "args": { "value": 7.0 }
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
                                "args": { "value": 8.0 }
                            }
                        },
                        "children": ["hidden"]
                    },
                    {
                        "id": "hidden",
                        "catalog_id": "basic_catalog",
                        "component_type": "Button",
                        "props": {
                            "label": "Hidden",
                            "action": {
                                "@call": "audio.dsp.biquad_eq",
                                "args": { "value": 9.0 }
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

    fn context_menu_fixture(surface_id: &str) -> (A2uiSurfaceAdapter, A2uiSurfaceState) {
        let catalog = export_doofusdock_a2ui_catalog().unwrap();
        let mut adapter = A2uiSurfaceAdapter::new(catalog, vec![]).unwrap();
        let stream = [
            json!({
                "type": "createSurface",
                "version": "1.0",
                "surface_id": surface_id,
                "title": "Context menu test",
                "catalog_ids": ["basic_catalog", "doofusdock_catalog"],
                "placement": { "mode": "docked" }
            })
            .to_string(),
            json!({
                "type": "updateComponents",
                "surface_id": surface_id,
                "root_id": "context_menu",
                "components": [
                    {
                        "id": "context_menu",
                        "catalog_id": "doofusdock_catalog",
                        "component_type": "ContextMenu",
                        "props": {
                            "enabled": true,
                            "accessible_name": "Editor menu"
                        },
                        "children": ["copy", "paste_special", "select_all"]
                    },
                    {
                        "id": "copy",
                        "catalog_id": "basic_catalog",
                        "component_type": "Button",
                        "props": {
                            "label": "Copy",
                            "action": {
                                "@call": "audio.dsp.biquad_eq",
                                "args": { "value": 2.0 }
                            }
                        }
                    },
                    {
                        "id": "paste_special",
                        "catalog_id": "basic_catalog",
                        "component_type": "Button",
                        "props": {
                            "label": "Paste Special",
                            "action": {
                                "@call": "audio.dsp.biquad_eq",
                                "args": { "value": 3.0 }
                            }
                        },
                        "children": ["paste_text", "paste_plain"]
                    },
                    {
                        "id": "paste_text",
                        "catalog_id": "basic_catalog",
                        "component_type": "Button",
                        "props": {
                            "label": "Paste Text",
                            "action": {
                                "@call": "audio.dsp.biquad_eq",
                                "args": { "value": 4.0 }
                            }
                        }
                    },
                    {
                        "id": "paste_plain",
                        "catalog_id": "basic_catalog",
                        "component_type": "Button",
                        "props": {
                            "label": "Paste Plain",
                            "action": {
                                "@call": "audio.dsp.biquad_eq",
                                "args": { "value": 5.0 }
                            }
                        }
                    },
                    {
                        "id": "select_all",
                        "catalog_id": "basic_catalog",
                        "component_type": "Button",
                        "props": {
                            "label": "Select All",
                            "action": {
                                "@call": "audio.dsp.biquad_eq",
                                "args": { "value": 6.0 }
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

    fn nested_menu_screen() -> Rect {
        Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(400.0, 300.0))
    }

    fn nested_menu_frame(
        egui_ctx: &egui::Context,
        adapter: &A2uiSurfaceAdapter,
        surface: &A2uiSurfaceState,
        input: egui::RawInput,
    ) -> (A2uiRenderReport, accesskit::TreeUpdate) {
        let mut report = A2uiRenderReport::default();
        let mut output = egui_ctx.run_ui(input, |ui| {
            report = render_a2ui_surface_with_catalog(ui, surface, adapter.catalog(), None, None);
        });
        output.textures_delta.clear();
        let update = output
            .platform_output
            .accesskit_update
            .expect("AccessKit tree update");
        (report, update)
    }

    fn nested_menu_plain_frame(
        egui_ctx: &egui::Context,
        adapter: &A2uiSurfaceAdapter,
        surface: &A2uiSurfaceState,
    ) -> (A2uiRenderReport, accesskit::TreeUpdate) {
        nested_menu_frame(
            egui_ctx,
            adapter,
            surface,
            egui::RawInput {
                screen_rect: Some(nested_menu_screen()),
                focused: true,
                ..Default::default()
            },
        )
    }

    fn nested_menu_label_center(
        egui_ctx: &egui::Context,
        adapter: &A2uiSurfaceAdapter,
        surface: &A2uiSurfaceState,
        label: &str,
    ) -> egui::Pos2 {
        let (_, update) = nested_menu_plain_frame(egui_ctx, adapter, surface);
        let bounds = update
            .nodes
            .iter()
            .map(|(_, node)| node)
            .find(|node| node.label() == Some(label))
            .and_then(|node| node.bounds())
            .unwrap_or_else(|| panic!("no AccessKit bounds for label {label}"));
        egui::pos2(
            ((bounds.x0 + bounds.x1) * 0.5) as f32,
            ((bounds.y0 + bounds.y1) * 0.5) as f32,
        )
    }

    fn nested_menu_click_at(
        egui_ctx: &egui::Context,
        adapter: &A2uiSurfaceAdapter,
        surface: &A2uiSurfaceState,
        pos: egui::Pos2,
        button: egui::PointerButton,
    ) -> (A2uiRenderReport, accesskit::TreeUpdate) {
        // A plain frame first: a click on the very first frame of a fresh
        // context does not register on the trigger, because its interact
        // state is only established once the layout has been rendered.
        let _ = nested_menu_plain_frame(egui_ctx, adapter, surface);
        let screen = nested_menu_screen();
        let press = egui::RawInput {
            screen_rect: Some(screen),
            focused: true,
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        };
        let _ = nested_menu_frame(egui_ctx, adapter, surface, press);
        let release = egui::RawInput {
            screen_rect: Some(screen),
            focused: true,
            events: vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button,
                    pressed: false,
                    modifiers: egui::Modifiers::NONE,
                },
            ],
            ..Default::default()
        };
        let (report, _) = nested_menu_frame(egui_ctx, adapter, surface, release);
        // One more plain frame: a freshly opened or closed popup only shows
        // its settled contents (to AccessKit) on the frame after the click.
        let (_, update) = nested_menu_plain_frame(egui_ctx, adapter, surface);
        (report, update)
    }

    fn nested_menu_click_label(
        egui_ctx: &egui::Context,
        adapter: &A2uiSurfaceAdapter,
        surface: &A2uiSurfaceState,
        label: &str,
    ) -> (A2uiRenderReport, accesskit::TreeUpdate) {
        let pos = nested_menu_label_center(egui_ctx, adapter, surface, label);
        nested_menu_click_at(
            egui_ctx,
            adapter,
            surface,
            pos,
            egui::PointerButton::Primary,
        )
    }

    fn nested_menu_right_click_at(
        egui_ctx: &egui::Context,
        adapter: &A2uiSurfaceAdapter,
        surface: &A2uiSurfaceState,
        pos: egui::Pos2,
    ) -> (A2uiRenderReport, accesskit::TreeUpdate) {
        nested_menu_click_at(
            egui_ctx,
            adapter,
            surface,
            pos,
            egui::PointerButton::Secondary,
        )
    }

    fn nested_menu_move_pointer(
        egui_ctx: &egui::Context,
        adapter: &A2uiSurfaceAdapter,
        surface: &A2uiSurfaceState,
        pos: egui::Pos2,
    ) -> (A2uiRenderReport, accesskit::TreeUpdate) {
        let screen = nested_menu_screen();
        let input = egui::RawInput {
            screen_rect: Some(screen),
            focused: true,
            events: vec![egui::Event::PointerMoved(pos)],
            ..Default::default()
        };
        let _ = nested_menu_frame(egui_ctx, adapter, surface, input);
        nested_menu_plain_frame(egui_ctx, adapter, surface)
    }

    fn nested_menu_send_key(
        egui_ctx: &egui::Context,
        adapter: &A2uiSurfaceAdapter,
        surface: &A2uiSurfaceState,
        key: egui::Key,
    ) -> (A2uiRenderReport, accesskit::TreeUpdate) {
        let screen = nested_menu_screen();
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
        let (report, _) = nested_menu_frame(egui_ctx, adapter, surface, input);
        // The close/open decision happens after the popup renders its
        // contents, so the key frame's own AccessKit tree still lists them;
        // one more plain frame shows the settled state.
        let (_, update) = nested_menu_plain_frame(egui_ctx, adapter, surface);
        (report, update)
    }

    fn update_has_label(update: &accesskit::TreeUpdate, label: &str) -> bool {
        update
            .nodes
            .iter()
            .any(|(_, node)| node.label() == Some(label))
    }

    fn update_has_menu_role(update: &accesskit::TreeUpdate) -> bool {
        update
            .nodes
            .iter()
            .any(|(_, node)| node.role() == accesskit::Role::Menu)
    }

    fn report_invokes_call(report: &A2uiRenderReport, call_id: &str) -> bool {
        report.events.iter().any(|event| {
            matches!(
                event,
                A2uiWidgetEvent::InvokeCall { call_id: id, .. } if id == call_id
            )
        })
    }

    #[test]
    fn menu_bar_parent_click_opens_menu_and_leaf_invokes_without_parent_action() {
        let egui_ctx = egui::Context::default();
        egui_ctx.enable_accesskit();
        let (adapter, surface) = nested_menu_bar_fixture("nested_menu_bar_click");

        let (report, update) = nested_menu_click_label(&egui_ctx, &adapter, &surface, "File");
        assert!(report.events.is_empty(), "opening a menu invokes nothing");
        assert!(update_has_label(&update, "Open"), "File menu did not open");
        assert!(
            update_has_label(&update, "Recent"),
            "File menu is missing Recent"
        );
        assert!(
            update_has_label(&update, "Save"),
            "File menu is missing Save"
        );
        assert!(update_has_menu_role(&update), "open menu has no Menu role");
        assert!(
            !update_has_label(&update, "Recent Item"),
            "submenu must not be open before its parent is entered"
        );

        let (report, update) = nested_menu_click_label(&egui_ctx, &adapter, &surface, "Open");
        assert!(
            report_invokes_call(&report, "ui_open"),
            "selecting Open must invoke its call"
        );
        assert!(
            !report_invokes_call(&report, "ui_file"),
            "a submenu parent must never invoke its own action"
        );
        assert!(
            !update_has_label(&update, "Open"),
            "selecting an item must close the menu"
        );
    }

    #[test]
    fn nested_submenu_opens_on_click_and_invokes_deep_leaf() {
        let egui_ctx = egui::Context::default();
        egui_ctx.enable_accesskit();
        let (adapter, surface) = nested_menu_bar_fixture("nested_menu_bar_deep");

        let (_, update) = nested_menu_click_label(&egui_ctx, &adapter, &surface, "File");
        assert!(update_has_label(&update, "Recent"));

        let (report, update) = nested_menu_click_label(&egui_ctx, &adapter, &surface, "Recent");
        assert!(
            report.events.is_empty(),
            "opening a submenu invokes nothing"
        );
        assert!(
            update_has_label(&update, "Recent Item"),
            "submenu did not open after clicking Recent"
        );
        assert!(
            update_has_label(&update, "Open"),
            "parent menu must stay open while a submenu is open"
        );

        let (report, update) =
            nested_menu_click_label(&egui_ctx, &adapter, &surface, "Recent Item");
        assert!(
            report_invokes_call(&report, "ui_recent_item"),
            "selecting the deep leaf must invoke its call"
        );
        assert!(
            !report_invokes_call(&report, "ui_recent"),
            "a submenu parent must never invoke its own action"
        );
        assert!(
            !update_has_label(&update, "Recent Item"),
            "selecting a deep leaf must close the whole menu"
        );
        assert!(
            !update_has_label(&update, "Open"),
            "selecting a deep leaf must close the parent menu too"
        );
    }

    #[test]
    fn nested_submenu_opens_on_hover_when_parent_menu_open() {
        let egui_ctx = egui::Context::default();
        egui_ctx.enable_accesskit();
        let (adapter, surface) = nested_menu_bar_fixture("nested_menu_bar_hover");

        let (_, update) = nested_menu_click_label(&egui_ctx, &adapter, &surface, "File");
        assert!(update_has_label(&update, "Recent"));

        let recent_pos = nested_menu_label_center(&egui_ctx, &adapter, &surface, "Recent");
        let (_, update) = nested_menu_move_pointer(&egui_ctx, &adapter, &surface, recent_pos);
        assert!(
            update_has_label(&update, "Recent Item"),
            "hovering a submenu parent must open its submenu"
        );
        assert!(
            update_has_label(&update, "Open"),
            "parent menu must stay open while a submenu is open"
        );
    }

    #[test]
    fn escape_closes_one_menu_level_at_a_time() {
        let egui_ctx = egui::Context::default();
        egui_ctx.enable_accesskit();
        let (adapter, surface) = nested_menu_bar_fixture("nested_menu_bar_escape");

        let (_, _) = nested_menu_click_label(&egui_ctx, &adapter, &surface, "File");
        let (_, _) = nested_menu_click_label(&egui_ctx, &adapter, &surface, "Recent");
        let (_, update) = nested_menu_plain_frame(&egui_ctx, &adapter, &surface);
        assert!(update_has_label(&update, "Recent Item"));

        let (report, update) =
            nested_menu_send_key(&egui_ctx, &adapter, &surface, egui::Key::Escape);
        assert!(report.events.is_empty(), "Escape invokes nothing");
        assert!(
            !update_has_label(&update, "Recent Item"),
            "one Escape must close the submenu"
        );
        assert!(
            update_has_label(&update, "Open"),
            "one Escape must leave the parent menu open"
        );

        let (_, update) = nested_menu_send_key(&egui_ctx, &adapter, &surface, egui::Key::Escape);
        assert!(
            !update_has_label(&update, "Open"),
            "a second Escape must close the parent menu"
        );
        assert!(
            update_has_label(&update, "File"),
            "the menu bar itself stays after Escape"
        );
    }

    #[test]
    fn outside_click_closes_open_menu_without_invoking() {
        let egui_ctx = egui::Context::default();
        egui_ctx.enable_accesskit();
        let (adapter, surface) = nested_menu_bar_fixture("nested_menu_bar_outside");

        let (_, update) = nested_menu_click_label(&egui_ctx, &adapter, &surface, "File");
        assert!(update_has_label(&update, "Open"));

        let (report, update) = nested_menu_click_at(
            &egui_ctx,
            &adapter,
            &surface,
            egui::pos2(390.0, 290.0),
            egui::PointerButton::Primary,
        );
        assert!(report.events.is_empty(), "outside click invokes nothing");
        assert!(
            !update_has_label(&update, "Open"),
            "outside click must close the menu"
        );
    }

    #[test]
    fn disabled_menu_bar_parent_does_not_open() {
        let egui_ctx = egui::Context::default();
        egui_ctx.enable_accesskit();
        let (adapter, surface) = nested_menu_bar_fixture("nested_menu_bar_disabled");

        let (report, update) = nested_menu_click_label(&egui_ctx, &adapter, &surface, "Disabled");
        assert!(report.events.is_empty(), "disabled parent invokes nothing");
        assert!(
            !update_has_label(&update, "Hidden"),
            "a disabled submenu parent must not open"
        );
    }

    #[test]
    fn menu_keyboard_navigation_enters_submenu_and_activates_deep_leaf() {
        let egui_ctx = egui::Context::default();
        egui_ctx.enable_accesskit();
        let (adapter, surface) = nested_menu_bar_fixture("nested_menu_bar_keyboard");

        // Click File: opens the menu and focuses the File button.
        let (_, update) = nested_menu_click_label(&egui_ctx, &adapter, &surface, "File");
        assert!(update_has_label(&update, "Open"));

        // ArrowDown moves focus into the menu (Open), then to Recent.
        let (report, _) = nested_menu_send_key(&egui_ctx, &adapter, &surface, egui::Key::ArrowDown);
        assert!(report.events.is_empty());
        let (report, _) = nested_menu_send_key(&egui_ctx, &adapter, &surface, egui::Key::ArrowDown);
        assert!(report.events.is_empty());

        // ArrowRight opens Recent's submenu and focuses its first item.
        let (_, update) =
            nested_menu_send_key(&egui_ctx, &adapter, &surface, egui::Key::ArrowRight);
        assert!(
            update_has_label(&update, "Recent Item"),
            "ArrowRight must open the submenu"
        );

        // ArrowDown moves to the second submenu item; Enter activates it.
        let (report, _) = nested_menu_send_key(&egui_ctx, &adapter, &surface, egui::Key::ArrowDown);
        assert!(report.events.is_empty());
        let (report, _) = nested_menu_send_key(&egui_ctx, &adapter, &surface, egui::Key::Enter);
        assert!(
            report_invokes_call(&report, "ui_recent_item2"),
            "Enter must activate the focused submenu item"
        );
    }

    #[test]
    fn menu_keyboard_arrow_left_returns_from_submenu_and_closes_it() {
        let egui_ctx = egui::Context::default();
        egui_ctx.enable_accesskit();
        let (adapter, surface) = nested_menu_bar_fixture("nested_menu_bar_arrow_left");

        let (_, _) = nested_menu_click_label(&egui_ctx, &adapter, &surface, "File");
        let (_, _) = nested_menu_send_key(&egui_ctx, &adapter, &surface, egui::Key::ArrowDown);
        let (_, _) = nested_menu_send_key(&egui_ctx, &adapter, &surface, egui::Key::ArrowDown);
        let (_, update) =
            nested_menu_send_key(&egui_ctx, &adapter, &surface, egui::Key::ArrowRight);
        assert!(update_has_label(&update, "Recent Item"));

        // ArrowLeft closes the submenu and returns focus to Recent.
        let (report, update) =
            nested_menu_send_key(&egui_ctx, &adapter, &surface, egui::Key::ArrowLeft);
        assert!(report.events.is_empty());
        assert!(
            !update_has_label(&update, "Recent Item"),
            "ArrowLeft must close the submenu"
        );
        assert!(
            update_has_label(&update, "Open"),
            "ArrowLeft must leave the parent menu open"
        );

        // Enter on the focused Recent parent reopens its submenu.
        let (_, update) = nested_menu_send_key(&egui_ctx, &adapter, &surface, egui::Key::Enter);
        assert!(
            update_has_label(&update, "Recent Item"),
            "Enter on a focused submenu parent must reopen it"
        );
    }

    #[test]
    fn menu_keyboard_home_end_move_within_open_menu() {
        let egui_ctx = egui::Context::default();
        egui_ctx.enable_accesskit();
        let (adapter, surface) = nested_menu_bar_fixture("nested_menu_bar_home_end");

        let (_, _) = nested_menu_click_label(&egui_ctx, &adapter, &surface, "File");
        // ArrowDown into the menu (Open), then End jumps to Save.
        let (_, _) = nested_menu_send_key(&egui_ctx, &adapter, &surface, egui::Key::ArrowDown);
        let (_, _) = nested_menu_send_key(&egui_ctx, &adapter, &surface, egui::Key::End);
        let (report, _) = nested_menu_send_key(&egui_ctx, &adapter, &surface, egui::Key::Space);
        assert!(
            report_invokes_call(&report, "ui_save"),
            "End must move focus to the last menu item"
        );

        // Reopen, Home jumps back to the first item.
        let (_, _) = nested_menu_click_label(&egui_ctx, &adapter, &surface, "File");
        let (_, _) = nested_menu_send_key(&egui_ctx, &adapter, &surface, egui::Key::ArrowDown);
        let (_, _) = nested_menu_send_key(&egui_ctx, &adapter, &surface, egui::Key::ArrowDown);
        let (_, _) = nested_menu_send_key(&egui_ctx, &adapter, &surface, egui::Key::Home);
        let (report, _) = nested_menu_send_key(&egui_ctx, &adapter, &surface, egui::Key::Enter);
        assert!(
            report_invokes_call(&report, "ui_open"),
            "Home must move focus to the first menu item"
        );
    }

    #[test]
    fn context_menu_right_click_opens_at_pointer_and_item_invokes() {
        let egui_ctx = egui::Context::default();
        egui_ctx.enable_accesskit();
        let (adapter, surface) = context_menu_fixture("context_menu_click");

        let (_, update) = nested_menu_plain_frame(&egui_ctx, &adapter, &surface);
        assert!(
            !update_has_label(&update, "Copy"),
            "context menu must start closed"
        );

        let (report, update) =
            nested_menu_right_click_at(&egui_ctx, &adapter, &surface, egui::pos2(200.0, 150.0));
        assert!(
            report.events.is_empty(),
            "opening a context menu invokes nothing"
        );
        assert!(
            update_has_label(&update, "Copy"),
            "right-click must open the menu"
        );
        assert!(
            update_has_label(&update, "Paste Special"),
            "context menu is missing Paste Special"
        );
        assert!(
            update_has_menu_role(&update),
            "open context menu has no Menu role"
        );

        let (report, update) = nested_menu_click_label(&egui_ctx, &adapter, &surface, "Copy");
        assert!(
            report_invokes_call(&report, "ui_copy"),
            "selecting Copy must invoke its call"
        );
        assert!(
            !update_has_label(&update, "Copy"),
            "selecting an item must close the context menu"
        );
    }

    #[test]
    fn context_menu_cascading_submenu_invokes_deep_leaf() {
        let egui_ctx = egui::Context::default();
        egui_ctx.enable_accesskit();
        let (adapter, surface) = context_menu_fixture("context_menu_cascade");

        let (_, _) =
            nested_menu_right_click_at(&egui_ctx, &adapter, &surface, egui::pos2(200.0, 150.0));
        let (report, update) =
            nested_menu_click_label(&egui_ctx, &adapter, &surface, "Paste Special");
        assert!(
            report.events.is_empty(),
            "opening a submenu invokes nothing"
        );
        assert!(
            update_has_label(&update, "Paste Text"),
            "cascading submenu did not open from the context menu"
        );
        assert!(
            update_has_label(&update, "Copy"),
            "parent menu must stay open while a submenu is open"
        );

        let (report, update) = nested_menu_click_label(&egui_ctx, &adapter, &surface, "Paste Text");
        assert!(
            report_invokes_call(&report, "ui_paste_text"),
            "selecting the deep leaf must invoke its call"
        );
        assert!(
            !report_invokes_call(&report, "ui_paste_special"),
            "a submenu parent must never invoke its own action"
        );
        assert!(
            !update_has_label(&update, "Copy"),
            "selecting a deep leaf must close the context menu"
        );
    }

    #[test]
    fn context_menu_key_opens_when_trigger_has_focus() {
        let egui_ctx = egui::Context::default();
        egui_ctx.enable_accesskit();
        let (adapter, surface) = context_menu_fixture("context_menu_key");

        // Primary-click the trigger area to focus it (no menu opens).
        let (report, update) = nested_menu_click_at(
            &egui_ctx,
            &adapter,
            &surface,
            egui::pos2(200.0, 150.0),
            egui::PointerButton::Primary,
        );
        assert!(report.events.is_empty());
        assert!(
            !update_has_label(&update, "Copy"),
            "primary click must not open a context menu"
        );

        // The context-menu key opens it at the pointer position.
        let (report, update) = nested_menu_send_key(&egui_ctx, &adapter, &surface, egui::Key::Menu);
        assert!(report.events.is_empty());
        assert!(
            update_has_label(&update, "Copy"),
            "context-menu key must open the menu"
        );

        // ArrowDown into the menu, then Enter activates Copy.
        let (_, _) = nested_menu_send_key(&egui_ctx, &adapter, &surface, egui::Key::ArrowDown);
        let (report, _) = nested_menu_send_key(&egui_ctx, &adapter, &surface, egui::Key::Enter);
        assert!(
            report_invokes_call(&report, "ui_copy"),
            "Enter must activate the focused context-menu item"
        );
    }

    /// Build a `basic_catalog` surface for the Batch 3 composition tests,
    /// mirroring the menu-bar fixture's JSONL stream shape.
    fn batch3_surface(
        surface_id: &str,
        root_id: &str,
        components: serde_json::Value,
        data_ops: serde_json::Value,
    ) -> (A2uiSurfaceAdapter, A2uiSurfaceState) {
        let catalog = export_doofusdock_a2ui_catalog().unwrap();
        let mut adapter = A2uiSurfaceAdapter::new(catalog, vec![]).unwrap();
        let stream = [
            json!({
                "type": "createSurface",
                "version": "1.0",
                "surface_id": surface_id,
                "title": "Batch 3 test",
                "catalog_ids": ["basic_catalog"],
                "placement": { "mode": "docked" }
            })
            .to_string(),
            json!({
                "type": "updateComponents",
                "surface_id": surface_id,
                "root_id": root_id,
                "components": components
            })
            .to_string(),
            json!({
                "type": "updateDataModel",
                "surface_id": surface_id,
                "ops": data_ops
            })
            .to_string(),
        ]
        .join("\n");
        adapter.apply_jsonl_stream(&stream, None).unwrap();
        let surface = adapter.surface(surface_id).unwrap().clone();
        (adapter, surface)
    }

    /// Press and release the primary pointer button at `pos`, mirroring the
    /// existing menu-bar click-test pattern. Returns the events from the
    /// press and release frames.
    fn batch3_click_pointer_at(
        egui_ctx: &egui::Context,
        surface: &A2uiSurfaceState,
        pos: egui::Pos2,
    ) -> Vec<A2uiWidgetEvent> {
        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(400.0, 300.0));
        run_frame(
            egui_ctx,
            egui::RawInput {
                screen_rect: Some(screen),
                focused: true,
                ..Default::default()
            },
            |ui| {
                render_a2ui_surface(ui, surface, None, None);
            },
        );
        let mut events = Vec::new();
        for pressed in [true, false] {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                focused: true,
                events: vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                ..Default::default()
            };
            let mut report = A2uiRenderReport::default();
            run_frame(egui_ctx, input, |ui| {
                report = render_a2ui_surface(ui, surface, None, None);
            });
            events.append(&mut report.events);
        }
        events
    }

    /// Render one frame and return its AccessKit tree update, for locating
    /// a widget's on-screen bounds by role and label.
    fn batch3_accesskit_update(
        egui_ctx: &egui::Context,
        surface: &A2uiSurfaceState,
    ) -> accesskit::TreeUpdate {
        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(400.0, 300.0));
        let mut out = egui_ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                focused: true,
                ..Default::default()
            },
            |ui| {
                render_a2ui_surface(ui, surface, None, None);
            },
        );
        out.textures_delta.clear();
        out.platform_output
            .accesskit_update
            .expect("AccessKit tree update")
    }

    fn batch3_node_center(
        update: &accesskit::TreeUpdate,
        role: accesskit::Role,
        label: &str,
    ) -> egui::Pos2 {
        let bounds = update
            .nodes
            .iter()
            .map(|(_, node)| node)
            .find(|node| node.role() == role && node.label() == Some(label))
            .and_then(|node| node.bounds())
            .unwrap_or_else(|| panic!("no AccessKit node with role {role:?} and label {label:?}"));
        egui::pos2(
            ((bounds.x0 + bounds.x1) * 0.5) as f32,
            ((bounds.y0 + bounds.y1) * 0.5) as f32,
        )
    }

    /// One frame carrying a key press and release; returns that frame's events.
    fn batch3_send_key(
        egui_ctx: &egui::Context,
        surface: &A2uiSurfaceState,
        key: egui::Key,
    ) -> Vec<A2uiWidgetEvent> {
        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(400.0, 300.0));
        let mut report = A2uiRenderReport::default();
        run_frame(
            egui_ctx,
            egui::RawInput {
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
            },
            |ui| {
                report = render_a2ui_surface(ui, surface, None, None);
            },
        );
        report.events
    }

    fn split_button_fixture(
        enabled: bool,
        surface_id: &str,
    ) -> (A2uiSurfaceAdapter, A2uiSurfaceState) {
        batch3_surface(
            surface_id,
            "split",
            json!([{
                "id": "split",
                "catalog_id": "basic_catalog",
                "component_type": "SplitButton",
                "props": {
                    "label": "Save",
                    "action": {
                        "@call": "audio.dsp.biquad_eq",
                        "args": { "value": 2.0 }
                    },
                    "options": ["Save As", "Export"],
                    "value": { "@path": "/choice" },
                    "enabled": enabled
                }
            }]),
            json!([{ "op": "set", "path": "/choice", "value": "Save As" }]),
        )
    }

    fn menu_button_fixture(
        enabled: bool,
        surface_id: &str,
    ) -> (A2uiSurfaceAdapter, A2uiSurfaceState) {
        batch3_surface(
            surface_id,
            "menu",
            json!([
                {
                    "id": "menu",
                    "catalog_id": "basic_catalog",
                    "component_type": "MenuButton",
                    "props": {
                        "label": "File",
                        "accessible_name": "File menu",
                        "enabled": enabled
                    },
                    "children": ["open", "save"]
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
                }
            ]),
            json!([]),
        )
    }

    #[test]
    fn split_button_main_click_invokes_primary_action_and_patches_nothing() {
        let egui_ctx = egui::Context::default();
        egui_ctx.enable_accesskit();
        let (_adapter, surface) = split_button_fixture(true, "split_button_main");
        let update = batch3_accesskit_update(&egui_ctx, &surface);
        let main_center = batch3_node_center(&update, accesskit::Role::Button, "Save");
        let events = batch3_click_pointer_at(&egui_ctx, &surface, main_center);
        assert_eq!(
            events,
            [A2uiWidgetEvent::InvokeCall {
                call_id: "ui_split".into(),
                function: "audio.dsp.biquad_eq".into(),
                args: BTreeMap::from([("value".to_string(), A2uiBoundValue::Literal(json!(2.0)),)]),
            }],
            "main-half click must invoke only the primary action"
        );
    }

    #[test]
    fn split_button_arrow_opens_dropdown_and_selecting_option_patches_value() {
        let egui_ctx = egui::Context::default();
        egui_ctx.enable_accesskit();
        let (_adapter, surface) = split_button_fixture(true, "split_button_arrow");
        let update = batch3_accesskit_update(&egui_ctx, &surface);
        let arrow_center = batch3_node_center(&update, accesskit::Role::Button, "Save options");
        let open_events = batch3_click_pointer_at(&egui_ctx, &surface, arrow_center);
        assert!(
            open_events.is_empty(),
            "opening the arrow popup must not invoke the primary action or patch the value, got {open_events:?}"
        );
        // Settle one frame after the popup's initial sizing pass, then the
        // option buttons are laid out and visible to AccessKit.
        let update = batch3_accesskit_update(&egui_ctx, &surface);
        assert!(
            update
                .nodes
                .iter()
                .any(|(_, node)| { node.role() == accesskit::Role::ListBox }),
            "arrow popup must expose a ListBox while open"
        );
        let option_center = batch3_node_center(&update, accesskit::Role::Button, "Export");
        let events = batch3_click_pointer_at(&egui_ctx, &surface, option_center);
        assert_eq!(
            events,
            [A2uiWidgetEvent::DataPatch {
                path: "/choice".into(),
                value: Value::String("Export".into()),
            }],
            "selecting an option must patch only the bound value"
        );
    }

    #[test]
    fn split_button_escape_closes_arrow_popup_without_patching() {
        let egui_ctx = egui::Context::default();
        egui_ctx.enable_accesskit();
        let (_adapter, surface) = split_button_fixture(true, "split_button_escape");
        let update = batch3_accesskit_update(&egui_ctx, &surface);
        let arrow_center = batch3_node_center(&update, accesskit::Role::Button, "Save options");
        let _ = batch3_click_pointer_at(&egui_ctx, &surface, arrow_center);
        let update = batch3_accesskit_update(&egui_ctx, &surface);
        let option_center = batch3_node_center(&update, accesskit::Role::Button, "Export");
        let escape_events = batch3_send_key(&egui_ctx, &surface, egui::Key::Escape);
        assert!(escape_events.is_empty());
        let update = batch3_accesskit_update(&egui_ctx, &surface);
        assert!(
            !update.nodes.iter().any(|(_, node)| {
                node.role() == accesskit::Role::Button && node.label() == Some("Export")
            }),
            "Escape must close the arrow popup"
        );
        let events = batch3_click_pointer_at(&egui_ctx, &surface, option_center);
        assert!(
            events.is_empty(),
            "clicking where the closed popup was must do nothing, got {events:?}"
        );
    }

    #[test]
    fn disabled_split_button_is_inert_and_exposes_both_halves_as_disabled() {
        let egui_ctx = egui::Context::default();
        egui_ctx.enable_accesskit();
        let (_adapter, surface) = split_button_fixture(false, "split_button_disabled");
        let update = batch3_accesskit_update(&egui_ctx, &surface);
        for label in ["Save", "Save options"] {
            assert!(
                update.nodes.iter().any(|(_, node)| {
                    node.role() == accesskit::Role::Button
                        && node.label() == Some(label)
                        && node.is_disabled()
                }),
                "disabled split button half `{label}` must be exposed as disabled"
            );
        }
        let main_center = batch3_node_center(&update, accesskit::Role::Button, "Save");
        let arrow_center = batch3_node_center(&update, accesskit::Role::Button, "Save options");
        assert!(batch3_click_pointer_at(&egui_ctx, &surface, main_center).is_empty());
        assert!(batch3_click_pointer_at(&egui_ctx, &surface, arrow_center).is_empty());
        let update = batch3_accesskit_update(&egui_ctx, &surface);
        assert!(
            !update.nodes.iter().any(|(_, node)| {
                node.role() == accesskit::Role::Button && node.label() == Some("Export")
            }),
            "disabled arrow must not open the popup"
        );
    }

    #[test]
    fn menu_button_click_opens_flat_menu_and_item_invokes_its_call() {
        let egui_ctx = egui::Context::default();
        egui_ctx.enable_accesskit();
        let (_adapter, surface) = menu_button_fixture(true, "menu_button_open");
        let update = batch3_accesskit_update(&egui_ctx, &surface);
        let trigger_center = batch3_node_center(&update, accesskit::Role::Button, "File menu");
        let open_events = batch3_click_pointer_at(&egui_ctx, &surface, trigger_center);
        assert!(
            open_events.is_empty(),
            "opening the menu must not invoke anything, got {open_events:?}"
        );
        let update = batch3_accesskit_update(&egui_ctx, &surface);
        assert!(
            update
                .nodes
                .iter()
                .any(|(_, node)| { node.role() == accesskit::Role::Menu }),
            "open menu popup must expose a Menu role"
        );
        let save_center = batch3_node_center(&update, accesskit::Role::Button, "Save");
        let events = batch3_click_pointer_at(&egui_ctx, &surface, save_center);
        assert!(
            events.iter().any(|event| matches!(
                event,
                A2uiWidgetEvent::InvokeCall { call_id, function, args }
                    if call_id == "ui_save"
                        && function == "audio.dsp.biquad_eq"
                        && args.get("value") == Some(&A2uiBoundValue::Literal(json!(3.0)))
            )),
            "selecting the Save item must invoke its call, got {events:?}"
        );
    }

    #[test]
    fn menu_button_escape_closes_menu_without_invoking() {
        let egui_ctx = egui::Context::default();
        egui_ctx.enable_accesskit();
        let (_adapter, surface) = menu_button_fixture(true, "menu_button_escape");
        let update = batch3_accesskit_update(&egui_ctx, &surface);
        let trigger_center = batch3_node_center(&update, accesskit::Role::Button, "File menu");
        let _ = batch3_click_pointer_at(&egui_ctx, &surface, trigger_center);
        let update = batch3_accesskit_update(&egui_ctx, &surface);
        let save_center = batch3_node_center(&update, accesskit::Role::Button, "Save");
        let escape_events = batch3_send_key(&egui_ctx, &surface, egui::Key::Escape);
        assert!(escape_events.is_empty());
        let update = batch3_accesskit_update(&egui_ctx, &surface);
        assert!(
            !update.nodes.iter().any(|(_, node)| {
                node.role() == accesskit::Role::Button && node.label() == Some("Save")
            }),
            "Escape must close the menu"
        );
        let events = batch3_click_pointer_at(&egui_ctx, &surface, save_center);
        assert!(
            events.is_empty(),
            "clicking where the closed menu was must do nothing, got {events:?}"
        );
    }

    #[test]
    fn disabled_menu_button_keeps_menu_closed() {
        let egui_ctx = egui::Context::default();
        egui_ctx.enable_accesskit();
        let (_adapter, surface) = menu_button_fixture(false, "menu_button_disabled");
        let update = batch3_accesskit_update(&egui_ctx, &surface);
        assert!(update.nodes.iter().any(|(_, node)| {
            node.role() == accesskit::Role::Button
                && node.label() == Some("File menu")
                && node.is_disabled()
        }));
        let trigger_center = batch3_node_center(&update, accesskit::Role::Button, "File menu");
        assert!(batch3_click_pointer_at(&egui_ctx, &surface, trigger_center).is_empty());
        let update = batch3_accesskit_update(&egui_ctx, &surface);
        assert!(
            !update.nodes.iter().any(|(_, node)| {
                node.role() == accesskit::Role::Button && node.label() == Some("Save")
            }),
            "disabled menu button must not open its menu"
        );
    }

    #[test]
    fn menu_button_skips_non_button_children() {
        let egui_ctx = egui::Context::default();
        egui_ctx.enable_accesskit();
        let (_adapter, surface) = batch3_surface(
            "menu_button_non_button_child",
            "menu",
            json!([
                {
                    "id": "menu",
                    "catalog_id": "basic_catalog",
                    "component_type": "MenuButton",
                    "props": { "label": "File" },
                    "children": ["note", "open"]
                },
                {
                    "id": "note",
                    "catalog_id": "basic_catalog",
                    "component_type": "Text",
                    "props": { "text": "Not a menu item" }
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
                }
            ]),
            json!([]),
        );
        let update = batch3_accesskit_update(&egui_ctx, &surface);
        let trigger_center = batch3_node_center(&update, accesskit::Role::Button, "File");
        let _ = batch3_click_pointer_at(&egui_ctx, &surface, trigger_center);
        // The menu is open: paint one frame and inspect shapes. A skipped
        // Text child must not be painted inside the popup; the Button child
        // still works.
        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(400.0, 300.0));
        let mut out = egui_ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                focused: true,
                ..Default::default()
            },
            |ui| {
                render_a2ui_surface(ui, &surface, None, None);
            },
        );
        out.textures_delta.clear();
        assert!(
            !out.shapes.iter().any(|clipped| match &clipped.shape {
                egui::Shape::Text(shape) => shape.galley.job.text == "Not a menu item",
                _ => false,
            }),
            "non-button children must not be rendered inside the menu popup"
        );
        let update = batch3_accesskit_update(&egui_ctx, &surface);
        let open_center = batch3_node_center(&update, accesskit::Role::Button, "Open");
        let events = batch3_click_pointer_at(&egui_ctx, &surface, open_center);
        assert!(
            events.iter().any(|event| matches!(
                event,
                A2uiWidgetEvent::InvokeCall { call_id, .. } if call_id == "ui_open"
            )),
            "button children must still invoke after a non-button sibling is skipped, got {events:?}"
        );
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

    /// Build a `basic_catalog` surface for the Batch 2 widgets (switch,
    /// tri-state checkbox, range slider) from raw component/data JSON.
    fn batch2_surface(
        surface_id: &str,
        root_id: &str,
        components: serde_json::Value,
        data_ops: serde_json::Value,
    ) -> (A2uiSurfaceAdapter, A2uiSurfaceState) {
        let catalog = export_doofusdock_a2ui_catalog().unwrap();
        let mut adapter = A2uiSurfaceAdapter::new(catalog, vec![]).unwrap();
        let stream = [
            json!({
                "type": "createSurface",
                "version": "1.0",
                "surface_id": surface_id,
                "title": "Batch 2 test",
                "catalog_ids": ["basic_catalog"],
                "placement": { "mode": "docked" }
            })
            .to_string(),
            json!({
                "type": "updateComponents",
                "surface_id": surface_id,
                "root_id": root_id,
                "components": components
            })
            .to_string(),
            json!({
                "type": "updateDataModel",
                "surface_id": surface_id,
                "ops": data_ops
            })
            .to_string(),
        ]
        .join("\n");
        adapter.apply_jsonl_stream(&stream, None).unwrap();
        let surface = adapter.surface(surface_id).unwrap().clone();
        (adapter, surface)
    }

    /// Press and release the primary pointer button at `pos`, mirroring the
    /// existing menu-bar click-test pattern. Returns the events from the
    /// press and release frames.
    fn batch2_click_pointer_at(
        egui_ctx: &egui::Context,
        surface: &A2uiSurfaceState,
        pos: egui::Pos2,
    ) -> Vec<A2uiWidgetEvent> {
        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(400.0, 300.0));
        run_frame(
            egui_ctx,
            egui::RawInput {
                screen_rect: Some(screen),
                focused: true,
                ..Default::default()
            },
            |ui| {
                render_a2ui_surface(ui, surface, None, None);
            },
        );
        let mut events = Vec::new();
        for pressed in [true, false] {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                focused: true,
                events: vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                ..Default::default()
            };
            let mut report = A2uiRenderReport::default();
            run_frame(egui_ctx, input, |ui| {
                report = render_a2ui_surface(ui, surface, None, None);
            });
            events.append(&mut report.events);
        }
        events
    }

    /// Painted rect shapes of one surface frame, for finding track geometry.
    fn batch2_surface_rects(egui_ctx: &egui::Context, surface: &A2uiSurfaceState) -> Vec<Rect> {
        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(400.0, 300.0));
        let mut out = egui_ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ui| {
                render_a2ui_surface(ui, surface, None, None);
            },
        );
        let rects: Vec<Rect> = out
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Rect(shape) => Some(shape.rect),
                _ => None,
            })
            .collect();
        out.textures_delta.clear();
        rects
    }

    #[test]
    fn switch_click_emits_bound_data_patch() {
        let egui_ctx = egui::Context::default();
        let (_adapter, surface) = batch2_surface(
            "enabled_switch",
            "switch",
            json!([{
                "id": "switch",
                "catalog_id": "basic_catalog",
                "component_type": "Switch",
                "props": {
                    "label": "Enable processing",
                    "checked": { "@path": "/processing/enabled" },
                    "enabled": true
                }
            }]),
            json!([{ "op": "set", "path": "/processing/enabled", "value": false }]),
        );
        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(400.0, 200.0));
        let mut switch_rect = Rect::NOTHING;
        run_frame(
            &egui_ctx,
            egui::RawInput {
                screen_rect: Some(screen),
                focused: true,
                ..Default::default()
            },
            |ui| {
                render_a2ui_surface(ui, &surface, None, None);
                switch_rect = ui.min_rect();
            },
        );
        let events = batch2_click_pointer_at(&egui_ctx, &surface, switch_rect.center());
        assert_eq!(
            events,
            [A2uiWidgetEvent::DataPatch {
                path: "/processing/enabled".into(),
                value: Value::Bool(true),
            }]
        );
    }

    #[test]
    fn disabled_switch_is_inert_and_exposed_as_disabled_to_accesskit() {
        let egui_ctx = egui::Context::default();
        egui_ctx.enable_accesskit();
        let (_adapter, surface) = batch2_surface(
            "disabled_switch",
            "switch_root",
            json!([
                {
                    "id": "switch_root",
                    "catalog_id": "basic_catalog",
                    "component_type": "Column",
                    "children": ["switch_alias", "switch_canonical"]
                },
                {
                    "id": "switch_alias",
                    "catalog_id": "basic_catalog",
                    "component_type": "Switch",
                    "props": {
                        "label": "Disabled through A2UI alias",
                        "checked": { "@path": "/enabled" },
                        "disabled": true
                    }
                },
                {
                    "id": "switch_canonical",
                    "catalog_id": "basic_catalog",
                    "component_type": "Switch",
                    "props": {
                        "label": "Disabled through UCM property",
                        "checked": { "@path": "/enabled" },
                        "enabled": false
                    }
                }
            ]),
            json!([{ "op": "set", "path": "/enabled", "value": false }]),
        );
        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(400.0, 200.0));
        let mut switch_rect = Rect::NOTHING;
        run_frame(
            &egui_ctx,
            egui::RawInput {
                screen_rect: Some(screen),
                focused: true,
                ..Default::default()
            },
            |ui| {
                render_a2ui_surface(ui, &surface, None, None);
                switch_rect = ui.min_rect();
            },
        );
        let press = egui::RawInput {
            screen_rect: Some(screen),
            focused: true,
            events: vec![
                egui::Event::PointerMoved(switch_rect.center()),
                egui::Event::PointerButton {
                    pos: switch_rect.center(),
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
                egui::Event::PointerMoved(switch_rect.center()),
                egui::Event::PointerButton {
                    pos: switch_rect.center(),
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
        let mut disabled_switch_count = 0;
        let mut output = egui_ctx.run_ui(release, &mut |ui: &mut egui::Ui| {
            report = render_a2ui_surface(ui, &surface, None, None);
        });
        output.textures_delta.clear();
        if let Some(update) = output.platform_output.accesskit_update {
            for (_, node) in &update.nodes {
                if node.role() == accesskit::Role::Switch
                    && matches!(
                        node.label(),
                        Some("Disabled through A2UI alias" | "Disabled through UCM property")
                    )
                {
                    disabled_switch_count += usize::from(node.is_disabled());
                }
            }
        }
        assert_eq!(
            disabled_switch_count, 2,
            "both protocol alias and canonical switch properties must expose disabled AccessKit state"
        );
        assert!(
            report.events.is_empty(),
            "disabled switch emitted an event: {:?}",
            report.events
        );
    }

    #[test]
    fn indeterminate_checkbox_click_activates_to_checked_and_clears_flag() {
        let egui_ctx = egui::Context::default();
        let (_adapter, surface) = batch2_surface(
            "indeterminate_checkbox",
            "checkbox",
            json!([{
                "id": "checkbox",
                "catalog_id": "basic_catalog",
                "component_type": "CheckBox",
                "props": {
                    "label": "Select all",
                    "checked": { "@path": "/sel" },
                    "indeterminate": { "@path": "/sel_mixed" },
                    "enabled": true
                }
            }]),
            json!([
                { "op": "set", "path": "/sel", "value": false },
                { "op": "set", "path": "/sel_mixed", "value": true }
            ]),
        );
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
        let events = batch2_click_pointer_at(&egui_ctx, &surface, checkbox_rect.center());
        assert_eq!(
            events,
            [
                A2uiWidgetEvent::DataPatch {
                    path: "/sel".into(),
                    value: Value::Bool(true),
                },
                A2uiWidgetEvent::DataPatch {
                    path: "/sel_mixed".into(),
                    value: Value::Bool(false),
                },
            ]
        );
    }

    #[test]
    fn range_slider_clicks_move_nearer_thumb_and_keep_order() {
        let egui_ctx = egui::Context::default();
        let (_adapter, surface) = batch2_surface(
            "range_slider_clicks",
            "range",
            json!([{
                "id": "range",
                "catalog_id": "basic_catalog",
                "component_type": "RangeSlider",
                "props": {
                    "label": "Gain range",
                    "low": { "@path": "/range/low" },
                    "high": { "@path": "/range/high" },
                    "min": 0.0,
                    "max": 100.0
                }
            }]),
            json!([
                { "op": "set", "path": "/range/low", "value": 25.0 },
                { "op": "set", "path": "/range/high", "value": 75.0 }
            ]),
        );
        let track = batch2_surface_rects(&egui_ctx, &surface)
            .into_iter()
            .find(|rect| (rect.width() - 150.0).abs() < 1.0 && (rect.height() - 22.0).abs() < 1.0)
            .expect("horizontal range track");
        // Left end is nearest the low thumb: only /range/low moves, near 0.
        let left = batch2_click_pointer_at(
            &egui_ctx,
            &surface,
            egui::pos2(track.min.x + 2.0, track.center().y),
        );
        assert!(
            left.iter().any(|event| matches!(
                event,
                A2uiWidgetEvent::DataPatch { path, value }
                    if path == "/range/low" && matches!(value.as_f64(), Some(v) if v < 10.0)
            )),
            "clicking the left end should patch /range/low near 0, got {left:?}"
        );
        assert!(
            left.iter().all(|event| !matches!(
                event,
                A2uiWidgetEvent::DataPatch { path, .. } if path == "/range/high"
            )),
            "clicking the left end must not move the high thumb, got {left:?}"
        );
        // Right end is nearest the high thumb: only /range/high moves, near 100.
        let right = batch2_click_pointer_at(
            &egui_ctx,
            &surface,
            egui::pos2(track.max.x - 2.0, track.center().y),
        );
        assert!(
            right.iter().any(|event| matches!(
                event,
                A2uiWidgetEvent::DataPatch { path, value }
                    if path == "/range/high" && matches!(value.as_f64(), Some(v) if v > 90.0)
            )),
            "clicking the right end should patch /range/high near 100, got {right:?}"
        );
        assert!(
            right.iter().all(|event| !matches!(
                event,
                A2uiWidgetEvent::DataPatch { path, .. } if path == "/range/low"
            )),
            "clicking the right end must not move the low thumb, got {right:?}"
        );
        // Middle leans to the high thumb here (55 is nearer 75 than 25):
        // high moves to ~55 while low stays put, so low <= high holds.
        let middle = batch2_click_pointer_at(
            &egui_ctx,
            &surface,
            egui::pos2(track.min.x + 82.5, track.center().y),
        );
        assert!(
            middle.iter().any(|event| matches!(
                event,
                A2uiWidgetEvent::DataPatch { path, value }
                    if path == "/range/high"
                        && matches!(value.as_f64(), Some(v) if (v - 55.0).abs() < 1.0)
            )),
            "clicking at 55% should patch /range/high to ~55, got {middle:?}"
        );
        assert!(
            middle.iter().all(|event| !matches!(
                event,
                A2uiWidgetEvent::DataPatch { path, .. } if path == "/range/low"
            )),
            "clicking at 55% must not move the low thumb, got {middle:?}"
        );
    }

    #[test]
    fn range_slider_discrete_snaps_to_step_grid() {
        let egui_ctx = egui::Context::default();
        let (_adapter, surface) = batch2_surface(
            "range_slider_discrete",
            "range",
            json!([{
                "id": "range",
                "catalog_id": "basic_catalog",
                "component_type": "RangeSlider",
                "props": {
                    "label": "Stepped range",
                    "low": { "@path": "/range/low" },
                    "high": { "@path": "/range/high" },
                    "min": 0.0,
                    "max": 100.0,
                    "step": 10.0,
                    "discrete": true
                }
            }]),
            json!([
                { "op": "set", "path": "/range/low", "value": 20.0 },
                { "op": "set", "path": "/range/high", "value": 80.0 }
            ]),
        );
        let track = batch2_surface_rects(&egui_ctx, &surface)
            .into_iter()
            .find(|rect| (rect.width() - 150.0).abs() < 1.0 && (rect.height() - 22.0).abs() < 1.0)
            .expect("horizontal range track");
        // 27% of the track is off-grid: the low patch must snap to 30,
        // never to the raw 27.
        let events = batch2_click_pointer_at(
            &egui_ctx,
            &surface,
            egui::pos2(track.min.x + 0.27 * track.width(), track.center().y),
        );
        assert!(
            events.iter().any(|event| matches!(
                event,
                A2uiWidgetEvent::DataPatch { path, value }
                    if path == "/range/low" && value.as_f64() == Some(30.0)
            )),
            "discrete click at 27 should patch /range/low to 30, got {events:?}"
        );
    }

    #[test]
    fn range_slider_vertical_orientation_renders_tall_track() {
        let egui_ctx = egui::Context::default();
        let (_adapter, surface) = batch2_surface(
            "range_slider_vertical",
            "range",
            json!([{
                "id": "range",
                "catalog_id": "basic_catalog",
                "component_type": "RangeSlider",
                "props": {
                    "label": "Vertical range",
                    "low": { "@path": "/range/low" },
                    "high": { "@path": "/range/high" },
                    "min": 0.0,
                    "max": 100.0,
                    "orientation": "vertical"
                }
            }]),
            json!([
                { "op": "set", "path": "/range/low", "value": 25.0 },
                { "op": "set", "path": "/range/high", "value": 75.0 }
            ]),
        );
        let rects = batch2_surface_rects(&egui_ctx, &surface);
        let track = rects
            .iter()
            .find(|rect| (rect.width() - 22.0).abs() < 1.0 && (rect.height() - 150.0).abs() < 1.0)
            .expect("vertical range track");
        // Top is the maximum: clicking it moves the high thumb near 100.
        let top = batch2_click_pointer_at(
            &egui_ctx,
            &surface,
            egui::pos2(track.center().x, track.min.y + 2.0),
        );
        assert!(
            top.iter().any(|event| matches!(
                event,
                A2uiWidgetEvent::DataPatch { path, value }
                    if path == "/range/high" && matches!(value.as_f64(), Some(v) if v > 90.0)
            )),
            "clicking the top of the vertical range should patch /range/high near 100, got {top:?}"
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

    #[test]
    fn batch8_compositions_have_dispatch_and_catalog_entries() {
        let catalog = export_doofusdock_a2ui_catalog().unwrap();
        let cases: [(&str, &str); 37] = [
            ("ui.link", "Link"),
            ("ui.command_link", "CommandLink"),
            ("ui.repeat_button", "RepeatButton"),
            ("ui.hold_to_confirm_button", "HoldToConfirmButton"),
            ("ui.two_step_confirmation", "TwoStepConfirmation"),
            ("ui.button_group", "ButtonGroup"),
            ("ui.transport_controls", "TransportControls"),
            ("ui.context_action_strip", "ContextActionStrip"),
            ("ui.overflow_action_menu", "OverflowActionMenu"),
            ("ui.undo_redo_controls", "UndoRedoControls"),
            ("ui.search_input", "SearchInput"),
            ("ui.autocomplete_input", "AutocompleteInput"),
            ("ui.one_time_code_input", "OneTimeCodeInput"),
            ("ui.token_input", "TokenInput"),
            ("ui.rich_text_inline_field", "RichTextInlineField"),
            ("ui.formula_input", "FormulaInput"),
            ("ui.shortcut_recorder", "ShortcutRecorder"),
            ("ui.range_text_input", "RangeTextInput"),
            ("ui.multi_select_dropdown", "MultiSelectDropdown"),
            ("ui.checklist_selector", "ChecklistSelector"),
            ("ui.tag_editor", "TagEditor"),
            ("ui.discrete_slider", "DiscreteSlider"),
            ("ui.breadcrumb", "Breadcrumb"),
            ("ui.navigation_rail", "NavigationRail"),
            ("ui.navigation_sidebar", "NavigationSidebar"),
            ("ui.tree_navigation", "TreeNavigation"),
            ("ui.accordion", "Accordion"),
            ("ui.pagination", "Pagination"),
            ("ui.wizard_stepper", "WizardStepper"),
            ("ui.command_palette", "CommandPalette"),
            ("ui.quick_switcher", "QuickSwitcher"),
            ("ui.jump_list", "JumpList"),
            ("ui.anchor_navigation", "AnchorNavigation"),
            ("ui.back_forward_navigation", "BackForwardNavigation"),
            ("ui.search_results_navigator", "SearchResultsNavigator"),
            ("ui.overflow_tabs", "OverflowTabs"),
            ("ui.docking_zone_selector", "DockingZoneSelector"),
        ];
        assert_eq!(cases.len(), 37);
        for (ucm_id, alias) in cases {
            assert_eq!(
                a2ui_renderer_kind(ucm_id),
                Some(A2uiRendererKind::Composition),
                "{ucm_id}"
            );
            let component = catalog
                .lookup_component("doofusdock_catalog", alias)
                .unwrap_or_else(|| panic!("missing catalog entry {alias}"));
            assert_eq!(component.ucm_id, ucm_id, "{alias}");
        }
    }

    #[test]
    fn extended_widgets_have_a2ui_dispatch() {
        let ids: &[&str] = &[
            "ui.stack_layout",
            "ui.row_layout",
            "ui.grid_layout",
            "ui.flow_layout",
            "ui.masonry_layout",
            "ui.wrap_layout",
            "ui.constraint_layout",
            "ui.absolute_canvas",
            "ui.resizable_pane",
            "ui.scrollable_region",
            "ui.group_box",
            "ui.card_container",
            "ui.collapsible_panel",
            "ui.drawer",
            "ui.carousel",
            "ui.window_shell",
            "ui.floating_tool_window",
            "ui.overlay_layer",
            "ui.divider",
            "ui.spacer",
            "ui.responsive_breakpoint_container",
            "ui.tooltip",
            "ui.popover",
            "ui.modal_dialog",
            "ui.modeless_dialog",
            "ui.confirmation_dialog",
            "ui.alert_banner",
            "ui.toast_notification",
            "ui.notification_center",
            "ui.badge",
            "ui.status_indicator",
            "ui.progress_bar",
            "ui.indeterminate_progress",
            "ui.circular_progress",
            "ui.spinner",
            "ui.skeleton_placeholder",
            "ui.empty_state",
            "ui.error_state",
            "ui.offline_state",
            "ui.inline_validation_message",
            "ui.help_bubble",
            "ui.task_progress_card",
            "ui.cancellation_control",
            "ui.undo_snackbar",
            "ui.virtualized_list",
            "ui.selectable_item_grid",
            "ui.data_table",
            "ui.tree_view",
            "ui.tree_table",
            "ui.thumbnail_gallery",
            "ui.master_detail_view",
            "ui.property_grid",
            "ui.spreadsheet_grid",
            "ui.pivot_table",
            "ui.kanban_board",
            "ui.gantt_editor",
            "ui.calendar_month_view",
            "ui.calendar_agenda",
            "ui.schedule_planner",
            "ui.filter_builder",
            "ui.sort_builder",
            "ui.column_chooser",
            "ui.data_pagination",
            "ui.drag_reorder_list",
            "ui.transfer_list",
            "ui.comparison_table",
            "ui.address_form",
            "ui.contact_editor",
            "ui.contact_picker",
            "ui.invoice_line_editor",
            "ui.order_status_tracker",
            "ui.cart_item_editor",
            "ui.quantity_stepper",
            "ui.rating_selector",
            "ui.review_summary",
            "ui.user_avatar",
            "ui.avatar_group",
            "ui.presence_indicator",
            "ui.permission_matrix",
            "ui.role_selector",
            "ui.settings_form",
            "ui.preferences_search",
            "ui.form_validation_summary",
            "ui.audit_log_viewer",
            "ui.activity_feed",
            "ui.file_transfer_queue",
            "ui.conflict_resolution_dialog",
            "ui.signature_pad",
            "ui.barcode_display",
            "ui.qr_code_display",
            "ui.dashboard_kpi_tile",
            "ui.line_chart",
            "ui.area_chart",
            "ui.bar_chart",
            "ui.grouped_bar_chart",
            "ui.stacked_bar_chart",
            "ui.histogram",
            "ui.scatter_plot",
            "ui.bubble_chart",
            "ui.pie_chart",
            "ui.donut_chart",
            "ui.radar_chart",
            "ui.polar_chart",
            "ui.heatmap",
            "ui.box_plot",
            "ui.violin_plot",
            "ui.candlestick_chart",
            "ui.waterfall_chart",
            "ui.funnel_chart",
            "ui.treemap",
            "ui.sunburst_chart",
            "ui.sankey_diagram",
            "ui.network_graph",
            "ui.chord_diagram",
            "ui.parallel_coordinates",
            "ui.contour_plot",
            "ui.density_plot",
            "ui.geographic_choropleth",
            "ui.point_map",
            "ui.route_map",
            "ui.timeline_chart",
            "ui.bullet_chart",
            "ui.error_bar_chart",
            "ui.vector_field_plot",
            "ui.surface_plot",
            "ui.peak_hold_meter",
            "ui.vu_meter",
            "ui.stereo_balance_control",
            "ui.xy_pad",
            "ui.pitch_bend_wheel",
            "ui.modulation_wheel",
            "ui.piano_roll",
            "ui.step_sequencer",
            "ui.drum_pad_grid",
            "ui.adsr_envelope_editor",
            "ui.multistage_envelope_editor",
            "ui.lfo_editor",
            "ui.wavetable_editor",
            "ui.eq_curve_editor",
            "ui.spectrogram",
            "ui.modulation_matrix",
            "ui.mixer_channel_strip",
            "ui.mixer_console",
            "ui.patch_bay",
            "ui.patch_cable",
            "ui.multitrack_audio_editor",
            "ui.preset_browser",
            "ui.midi_learn_indicator",
            "ui.audio_player",
            "ui.video_player",
            "ui.media_transport_bar",
            "ui.playback_scrubber",
            "ui.buffered_seek_bar",
            "ui.playback_queue",
            "ui.album_artwork_display",
            "ui.volume_control",
            "ui.playback_speed_selector",
            "ui.repeat_mode_selector",
            "ui.shuffle_mode_control",
            "ui.subtitle_selector",
            "ui.audio_track_selector",
            "ui.video_quality_selector",
            "ui.picture_in_picture_overlay",
            "ui.media_thumbnail_strip",
            "ui.image_viewer",
            "ui.image_zoom_navigator",
            "ui.chapter_navigation",
            "ui.digital_numeric_display",
            "ui.strip_chart",
            "ui.signal_trace",
            "ui.logic_analyzer",
            "ui.timing_diagram",
            "ui.vector_crt_display",
            "ui.polar_instrument_display",
            "ui.compass_rose",
            "ui.artificial_horizon",
            "ui.altitude_tape",
            "ui.speed_tape",
            "ui.digital_multimeter_display",
            "ui.scientific_calculator_keypad",
            "ui.coordinate_readout",
            "ui.crosshair_reticle",
            "ui.precision_measurement_caliper",
            "ui.tolerance_band_indicator",
            "ui.circuit_schematic_editor",
            "ui.waveform_generator_editor",
            "ui.data_acquisition_channel_panel",
            "ui.node_graph_editor",
            "ui.node_port",
            "ui.connection_edge",
            "ui.layer_stack",
            "ui.layer_visibility_control",
            "ui.layer_blend_mode_selector",
            "ui.transform_gizmo",
            "ui.rotation_handle",
            "ui.resize_handle",
            "ui.anchor_point_editor",
            "ui.vector_path_editor",
            "ui.bezier_handle",
            "ui.pen_tool_cursor",
            "ui.crop_frame",
            "ui.mask_editor",
            "ui.lasso_selection",
            "ui.marquee_selection",
            "ui.brush_cursor",
            "ui.brush_settings_panel",
            "ui.ruler",
            "ui.guide_line",
            "ui.snap_indicator",
            "ui.color_curves_editor",
            "ui.gradient_stop_editor",
            "ui.animation_timeline",
            "ui.keyframe_editor",
            "ui.onion_skin_overlay",
            "ui.filmstrip",
            "ui.scene_hierarchy",
            "ui.camera_orbit_control",
            "ui.material_inspector",
            "ui.plain_text_editor",
            "ui.code_editor",
            "ui.rich_text_editor",
            "ui.markdown_editor",
            "ui.html_preview",
            "ui.pdf_viewer",
            "ui.paginated_document_viewer",
            "ui.hex_editor",
            "ui.terminal_emulator",
            "ui.merge_conflict_editor",
            "ui.line_number_gutter",
            "ui.code_folding_gutter",
            "ui.document.minimap",
            "ui.breakpoint_gutter",
            "ui.diagnostics_panel",
            "ui.find_replace_panel",
            "ui.document_outline",
            "ui.annotation_sidebar",
            "ui.comment_thread",
            "ui.footnote_editor",
            "ui.equation_editor",
            "ui.message_bubble",
            "ui.chat_composer",
            "ui.streaming_response_block",
            "ui.tool_input_output_inspector",
            "ui.approval_request_card",
            "ui.plan_viewer",
            "ui.task_dependency_tree",
            "ui.agent_roster",
            "ui.model_selector",
            "ui.token_usage_display",
            "ui.context_budget_indicator",
            "ui.citation_chip",
            "ui.source_preview_card",
            "ui.artifact_panel",
            "ui.conversation_history_browser",
            "ui.prompt_template_editor",
            "ui.conversation_branch_navigator",
            "ui.run_timeline",
            "ui.evidence_inspector",
            "ui.inline_interactive_artifact_host",
            "ui.health_bar",
            "ui.stamina_bar",
            "ui.experience_bar",
            "ui.inventory_slot",
            "ui.inventory_grid",
            "ui.equipment_panel",
            "ui.hotbar",
            "ui.radial_action_menu",
            "ui.game.minimap_display",
            "ui.world_map_panel",
            "ui.quest_tracker",
            "ui.dialogue_choice_panel",
            "ui.cooldown_indicator",
            "ui.damage_number_overlay",
            "ui.reticle",
            "ui.objective_marker",
            "ui.skill_tree",
            "ui.character_stats_panel",
            "ui.scoreboard",
            "ui.controller_button_prompt",
            "ui.grouped_list",
            "ui.sparkline_card",
            "ui.meter_gauge",
            "ui.slider_bar",
            "ui.piano_keyboard",
            "ui.audio.oscilloscope",
            "ui.text.marquee",
            "ui.clock.readout",
            "ui.viewport_3d",
        ];
        assert_eq!(ids.len(), 288);
        for id in ids {
            assert_eq!(
                a2ui_renderer_kind(id),
                Some(A2uiRendererKind::Extended),
                "{id}"
            );
        }
        let catalog = export_doofusdock_a2ui_catalog().unwrap();
        for alias in [
            "StackLayout",
            "Tooltip",
            "VirtualizedList",
            "AddressForm",
            "LineChart",
            "PeakHoldMeter",
            "AudioPlayer",
            "DigitalNumericDisplay",
            "NodeGraphEditor",
            "PlainTextEditor",
            "MessageBubble",
            "HealthBar",
        ] {
            assert!(
                catalog
                    .lookup_component("doofusdock_catalog", alias)
                    .is_some(),
                "missing catalog entry {alias}"
            );
        }
    }

    #[test]
    fn extended_widgets_render_without_unsupported_placeholder() {
        let ctx = egui::Context::default();
        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(800.0, 640.0));
        for kind in [
            "StackLayout",
            "Tooltip",
            "VirtualizedList",
            "AddressForm",
            "LineChart",
            "PeakHoldMeter",
            "AudioPlayer",
            "DigitalNumericDisplay",
            "NodeGraphEditor",
            "PlainTextEditor",
            "MessageBubble",
            "HealthBar",
        ] {
            let catalog = export_doofusdock_a2ui_catalog().unwrap();
            let mut adapter = A2uiSurfaceAdapter::new(catalog, vec![]).unwrap();
            let stream = [
                json!({ "type": "createSurface", "version": "1.0", "surface_id": "ext",
                         "title": "Extended", "catalog_ids": ["doofusdock_catalog"],
                         "placement": { "mode": "docked" } })
                .to_string(),
                json!({ "type": "updateDataModel", "surface_id": "ext",
                         "ops": [{ "op": "set", "path": "/v", "value": "Alpha" },
                                 { "op": "set", "path": "/amt", "value": 0.5 }] })
                .to_string(),
                json!({ "type": "updateComponents", "surface_id": "ext", "root_id": "root",
                         "components": [{ "id": "root", "catalog_id": "doofusdock_catalog",
                            "component_type": kind,
                            "props": { "label": kind, "accessible_name": kind,
                                        "text": "Sample", "value": { "path": "/v" },
                                        "amount": { "path": "/amt" },
                                        "options": ["Alpha", "Beta"],
                                        "items": ["Alpha", "Beta"],
                                        "series": [0.2, 0.6, 0.4, 0.9],
                                        "rows": [["Alpha", "1"], ["Beta", "2"]],
                                        "columns": ["Name", "Value"] } }] })
                .to_string(),
            ]
            .join("\n");
            adapter.apply_jsonl_stream(&stream, None).unwrap();
            let surface = adapter.surface("ext").unwrap().clone();
            let mut report = A2uiRenderReport::default();
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                &mut |ui: &mut Ui| {
                    report = render_a2ui_surface(ui, &surface, None, None);
                },
            );
            assert_eq!(report.rendered_nodes, 1, "{kind}");
            let texts: Vec<String> = out
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
                    _ => None,
                })
                .collect();
            assert!(
                !texts
                    .iter()
                    .any(|t| t.contains("no compatible egui renderer")),
                "{kind} rendered placeholder: {texts:?}"
            );
            out.textures_delta.clear();
        }
    }

    #[test]
    fn completeness_helpers_formula_mnemonic_hsv_locale() {
        assert_eq!(evaluate_formula("=1+2*3", &[]), Some(7.0));
        assert_eq!(evaluate_formula("=(1+2)^2", &[]), Some(9.0));
        assert_eq!(
            evaluate_formula(
                "=SUM(A1:A3)",
                &["A1=1".into(), "A2=2".into(), "A3=3".into()]
            ),
            Some(6.0)
        );
        assert_eq!(
            evaluate_formula("=AVG(B1:B2)+ABS(-1)", &["B1=2".into(), "B2=4".into()]),
            Some(4.0)
        );
        assert_eq!(evaluate_formula("=SUM(Z9:Z9)", &[]), None);
        assert_eq!(evaluate_formula("1+1", &[]), None);
        assert_eq!(mnemonic_label("&File"), ("File".to_owned(), Some('f')));
        assert_eq!(
            mnemonic_label("Save && Close"),
            ("Save & Close".to_owned(), None)
        );
        assert_eq!(hsv_to_rgb(0.0, 1.0, 1.0), (255, 0, 0));
        assert_eq!(hsv_to_rgb(120.0, 1.0, 1.0), (0, 255, 0));
        let (h, sat, v) = rgb_to_hsv(0, 0, 255);
        assert!((h - 240.0).abs() < 0.01 && sat == 1.0 && v == 1.0);
        assert_eq!(
            parse_hex_color_alpha("#11223344"),
            Some((0x11, 0x22, 0x33, 0x44))
        );
        assert_eq!(format_hex_color_alpha(0x11, 0x22, 0x33, 0x44), "#11223344");
        assert_eq!(localized_month_names("es")[0], "enero");
        assert_eq!(localized_weekday_names("de")[6], "So");
        assert_eq!(parse_hh_mm_ss("23:59:58"), Some((23, 59, 58)));
    }

    #[test]
    fn batch8_compositions_render_without_unsupported_placeholder() {
        // One representative per group, rendered through a real surface.
        let ctx = egui::Context::default();
        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(640.0, 480.0));
        for kind in [
            "Breadcrumb",
            "SearchInput",
            "Pagination",
            "ButtonGroup",
            "ChecklistSelector",
            "DockingZoneSelector",
            "CommandPalette",
            "WizardStepper",
            "TokenInput",
            "DiscreteSlider",
        ] {
            let catalog = export_doofusdock_a2ui_catalog().unwrap();
            let mut adapter = A2uiSurfaceAdapter::new(catalog, vec![]).unwrap();
            let stream = [
                json!({ "type": "createSurface", "version": "1.0", "surface_id": "b8",
                         "title": "Batch 8", "catalog_ids": ["doofusdock_catalog"],
                         "placement": { "mode": "docked" } })
                .to_string(),
                json!({ "type": "updateDataModel", "surface_id": "b8",
                         "ops": [{ "op": "set", "path": "/v", "value": "Alpha" }, { "op": "set", "path": "/sel", "value": ["Alpha"] }, { "op": "set", "path": "/page", "value": 2 }] })
                .to_string(),
                json!({ "type": "updateComponents", "surface_id": "b8", "root_id": "root",
                         "components": [{ "id": "root", "catalog_id": "doofusdock_catalog",
                            "component_type": kind,
                            "props": { "label": kind, "value": { "path": "/v" },
                                        "options": ["Alpha", "Beta"],
                                        "selected_values": { "path": "/sel" },
                                        "page": { "path": "/page" }, "total_pages": 5 } }] })
                .to_string(),
            ]
            .join("\n");
            adapter.apply_jsonl_stream(&stream, None).unwrap();
            let surface = adapter.surface("b8").unwrap().clone();
            let mut report = A2uiRenderReport::default();
            let mut out = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    ..Default::default()
                },
                &mut |ui: &mut Ui| {
                    report = render_a2ui_surface(ui, &surface, None, None);
                },
            );
            assert_eq!(report.rendered_nodes, 1, "{kind}");
            let texts: Vec<String> = out
                .shapes
                .iter()
                .filter_map(|clipped| match &clipped.shape {
                    egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
                    _ => None,
                })
                .collect();
            assert!(
                !texts
                    .iter()
                    .any(|t| t.contains("no compatible egui renderer")),
                "{kind} rendered placeholder: {texts:?}"
            );
            out.textures_delta.clear();
        }
    }

    fn picker_surface(
        surface_id: &str,
        component_type: &str,
        props: Value,
    ) -> (A2uiSurfaceAdapter, A2uiSurfaceState) {
        let catalog = export_doofusdock_a2ui_catalog().unwrap();
        let mut adapter = A2uiSurfaceAdapter::new(catalog, vec![]).unwrap();
        let stream = [
            json!({
                "type": "createSurface", "version": "1.0", "surface_id": surface_id,
                "title": "Picker test", "catalog_ids": ["basic_catalog", "doofusdock_catalog"],
                "placement": { "mode": "docked" }
            })
            .to_string(),
            json!({
                "type": "updateComponents", "surface_id": surface_id, "root_id": "picker",
                "components": [{
                    "id": "picker", "catalog_id": "doofusdock_catalog",
                    "component_type": component_type, "props": props
                }]
            })
            .to_string(),
        ]
        .join("\n");
        adapter.apply_jsonl_stream(&stream, None).unwrap();
        let surface = adapter.surface(surface_id).unwrap().clone();
        (adapter, surface)
    }

    fn picker_click_label(
        adapter: &A2uiSurfaceAdapter,
        surface: &A2uiSurfaceState,
        label: &str,
    ) -> A2uiRenderReport {
        let egui_ctx = egui::Context::default();
        egui_ctx.enable_accesskit();
        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(640.0, 640.0));
        let mut first = egui_ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                focused: true,
                ..Default::default()
            },
            |ui| {
                render_a2ui_surface_with_catalog(ui, surface, adapter.catalog(), None, None);
            },
        );
        first.textures_delta.clear();
        let update = first
            .platform_output
            .accesskit_update
            .expect("AccessKit tree");
        let bounds = update
            .nodes
            .iter()
            .map(|(_, node)| node)
            .find(|node| node.label() == Some(label))
            .and_then(|node| node.bounds())
            .unwrap_or_else(|| panic!("no AccessKit node labelled {label}"));
        let pos = egui::pos2(
            ((bounds.x0 + bounds.x1) * 0.5) as f32,
            ((bounds.y0 + bounds.y1) * 0.5) as f32,
        );
        for pressed in [true, false] {
            run_frame(
                &egui_ctx,
                egui::RawInput {
                    screen_rect: Some(screen),
                    focused: true,
                    events: vec![
                        egui::Event::PointerMoved(pos),
                        egui::Event::PointerButton {
                            pos,
                            button: egui::PointerButton::Primary,
                            pressed,
                            modifiers: egui::Modifiers::NONE,
                        },
                    ],
                    ..Default::default()
                },
                |ui| {
                    render_a2ui_surface_with_catalog(ui, surface, adapter.catalog(), None, None);
                },
            );
        }
        // Final frame at the same position captures the click release report.
        let mut report = A2uiRenderReport::default();
        run_frame(
            &egui_ctx,
            egui::RawInput {
                screen_rect: Some(screen),
                focused: true,
                events: vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: true,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                ..Default::default()
            },
            |ui| {
                render_a2ui_surface_with_catalog(ui, surface, adapter.catalog(), None, None);
            },
        );
        run_frame(
            &egui_ctx,
            egui::RawInput {
                screen_rect: Some(screen),
                focused: true,
                events: vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed: false,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                ..Default::default()
            },
            |ui| {
                report =
                    render_a2ui_surface_with_catalog(ui, surface, adapter.catalog(), None, None);
            },
        );
        report
    }

    #[test]
    fn all_pickers_have_a2ui_dispatch_and_render_without_placeholder() {
        for (ucm_id, component_type, props) in [
            (
                "ui.date_picker",
                "DatePicker",
                json!({"value": {"@path": "/v"}}),
            ),
            (
                "ui.date_range_picker",
                "DateRangePicker",
                json!({"start_value": {"@path": "/s"}, "end_value": {"@path": "/e"}}),
            ),
            (
                "ui.time_picker",
                "TimePicker",
                json!({"value": {"@path": "/v"}}),
            ),
            (
                "ui.date_time_picker",
                "DateTimePicker",
                json!({"value": {"@path": "/v"}}),
            ),
            (
                "ui.color_picker",
                "ColorPicker",
                json!({"value": {"@path": "/v"}}),
            ),
            (
                "ui.gradient_picker",
                "GradientPicker",
                json!({"stops": {"@path": "/v"}, "angle": {"@path": "/a"}}),
            ),
            (
                "ui.font_picker",
                "FontPicker",
                json!({"value": {"@path": "/v"}, "size": {"@path": "/z"}, "weight": {"@path": "/w"}}),
            ),
            (
                "ui.icon_picker",
                "IconPicker",
                json!({"value": {"@path": "/v"}}),
            ),
            (
                "ui.emoji_picker",
                "EmojiPicker",
                json!({"value": {"@path": "/v"}}),
            ),
            (
                "ui.file_chooser",
                "FileChooser",
                json!({"value": {"@path": "/v"}, "entries": ["a.txt", "sub/"]}),
            ),
            (
                "ui.directory_chooser",
                "DirectoryChooser",
                json!({"value": {"@path": "/v"}, "entries": ["a.txt", "sub/"]}),
            ),
        ] {
            assert_eq!(
                a2ui_renderer_kind(ucm_id),
                Some(A2uiRendererKind::Picker),
                "{ucm_id}"
            );
            let (adapter, surface) =
                picker_surface(&format!("picker_{component_type}"), component_type, props);
            let egui_ctx = egui::Context::default();
            let mut report = A2uiRenderReport::default();
            let mut out = egui_ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(
                        egui::pos2(0.0, 0.0),
                        vec2(640.0, 640.0),
                    )),
                    ..Default::default()
                },
                |ui| {
                    report = render_a2ui_surface_with_catalog(
                        ui,
                        &surface,
                        adapter.catalog(),
                        None,
                        None,
                    );
                },
            );
            out.textures_delta.clear();
            assert_eq!(report.rendered_nodes, 1, "{component_type}");
            assert!(
                out.shapes.iter().all(|clipped| match &clipped.shape {
                    egui::Shape::Text(shape) => !shape
                        .galley
                        .job
                        .text
                        .contains("no compatible egui renderer"),
                    _ => true,
                }),
                "{component_type} must not render the unsupported placeholder"
            );
        }
    }

    #[test]
    fn picker_date_and_color_helpers_are_strict() {
        assert_eq!(parse_iso_date("2024-02-29"), Some((2024, 2, 29)));
        assert_eq!(parse_iso_date("2026-02-29"), None);
        assert_eq!(parse_iso_date("2026-13-01"), None);
        assert_eq!(parse_iso_date("2026-1-1"), None);
        assert_eq!(weekday_monday0(2026, 1, 1), 3); // Thursday
        assert_eq!(parse_hh_mm("23:59"), Some((23, 59)));
        assert_eq!(parse_hh_mm("24:00"), None);
        assert_eq!(parse_hex_color("#F59E28"), Some((0xF5, 0x9E, 0x28)));
        assert_eq!(parse_hex_color("red"), None);
        assert_eq!(format_hex_color(0xF5, 0x9E, 0x28), "#F59E28");
    }

    #[test]
    fn picker_calendar_click_patches_iso_date() {
        let (adapter, surface) = picker_surface(
            "picker_date_click",
            "DatePicker",
            json!({"label": "Due", "value": {"@path": "/due"}}),
        );
        // Calendar seeds to January 2026 when no value is bound.
        let report = picker_click_label(&adapter, &surface, "2026-01-15");
        assert!(
            report.events.iter().any(|event| matches!(
                event,
                A2uiWidgetEvent::DataPatch { path, value }
                    if path == "/due" && value == &json!("2026-01-15")
            )),
            "events: {:?}",
            report.events
        );
    }

    #[test]
    fn picker_emoji_and_file_chooser_clicks_patch_value() {
        let (adapter, surface) = picker_surface(
            "picker_emoji_click",
            "EmojiPicker",
            json!({"value": {"@path": "/emoji"}, "options": ["😀", "🚀"]}),
        );
        let report = picker_click_label(&adapter, &surface, "🚀");
        assert!(
            report.events.iter().any(|event| matches!(
                event,
                A2uiWidgetEvent::DataPatch { path, value }
                    if path == "/emoji" && value == &json!("🚀")
            )),
            "events: {:?}",
            report.events
        );

        let (adapter, surface) = picker_surface(
            "picker_file_click",
            "FileChooser",
            json!({
                "value": {"@path": "/file"}, "directory": "docs",
                "entries": ["notes.txt", "sub/", "image.png"], "extensions": ["txt"]
            }),
        );
        let report = picker_click_label(&adapter, &surface, "notes.txt");
        assert!(
            report.events.iter().any(|event| matches!(
                event,
                A2uiWidgetEvent::DataPatch { path, value }
                    if path == "/file" && value == &json!("docs/notes.txt")
            )),
            "events: {:?}",
            report.events
        );
    }

    #[test]
    fn chooser_listing_is_bounded_and_surfaces_errors() {
        let dir = std::env::temp_dir().join(format!("doofus-picker-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        for name in ["a.txt", "b.txt", "c.txt"] {
            std::fs::write(dir.join(name), b"x").unwrap();
        }
        let listing = list_directory_bounded(dir.to_str().unwrap(), 2);
        assert!(listing.error.is_none());
        assert_eq!(listing.entries.len(), 2);
        assert!(listing.truncated);
        let missing = list_directory_bounded("/definitely/not/a/real/dir-xyz", 10);
        assert!(missing.error.is_some());
        assert!(missing.entries.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    // --- Batch 4: typed text-input variants (WREF-INP-007..016) ---

    #[test]
    fn typed_numeric_input_accepts_prefixes_and_rejects_out_of_range() {
        let accepts = |text: &str| typed_text_input_accepts("number", text, None, None, None, "");
        assert!(accepts(""));
        assert!(accepts("-"));
        assert!(accepts("-12"));
        assert!(accepts("12."));
        assert!(accepts(".5"));
        assert!(accepts("12.5"));
        assert!(!accepts("12a"));
        assert!(!accepts("1.2.3"));
        assert!(!accepts("--1"));
        assert!(!accepts("1e3"), "exponent notation belongs to scientific");
        assert!(!accepts(" "));
        // Range: "1" is a prefix of "10", so it stays accepted while typing.
        assert!(typed_text_input_accepts(
            "number",
            "1",
            Some(10.0),
            Some(20.0),
            None,
            ""
        ));
        assert!(typed_text_input_accepts(
            "number",
            "15",
            Some(10.0),
            Some(20.0),
            None,
            ""
        ));
        assert!(!typed_text_input_accepts(
            "number",
            "3",
            Some(10.0),
            Some(20.0),
            None,
            ""
        ));
        assert!(!typed_text_input_accepts(
            "number",
            "25",
            Some(10.0),
            Some(20.0),
            None,
            ""
        ));
        assert!(typed_text_input_accepts(
            "number",
            "-",
            Some(-20.0),
            Some(-10.0),
            None,
            ""
        ));
        assert!(!typed_text_input_accepts(
            "number",
            "5",
            Some(-20.0),
            Some(-10.0),
            None,
            ""
        ));
    }

    #[test]
    fn typed_decimal_currency_percent_input_enforces_places_and_bounds() {
        assert!(typed_text_input_accepts(
            "decimal", "12.34", None, None, None, ""
        ));
        assert!(!typed_text_input_accepts(
            "decimal", "12.345", None, None, None, ""
        ));
        assert!(typed_text_input_accepts(
            "decimal",
            "12.345",
            None,
            None,
            Some(3),
            ""
        ));
        assert!(typed_text_input_accepts(
            "currency", "9.99", None, None, None, ""
        ));
        assert!(!typed_text_input_accepts(
            "currency", "9.999", None, None, None, ""
        ));
        // Percent is 0-100 by construction; "150" can never become valid.
        assert!(typed_text_input_accepts(
            "percent", "99", None, None, None, ""
        ));
        assert!(typed_text_input_accepts(
            "percent", "100", None, None, None, ""
        ));
        assert!(!typed_text_input_accepts(
            "percent", "150", None, None, None, ""
        ));
        assert!(!typed_text_input_accepts(
            "percent", "-5", None, None, None, ""
        ));
        assert!(typed_text_input_accepts(
            "percent", "12.5", None, None, None, ""
        ));
        assert!(!typed_text_input_accepts(
            "percent", "12.555", None, None, None, ""
        ));
    }

    #[test]
    fn typed_unit_and_scientific_input_accepts_matching_suffix_and_exponent() {
        assert!(typed_text_input_accepts(
            "unit", "12", None, None, None, "kg"
        ));
        assert!(typed_text_input_accepts(
            "unit", "12 kg", None, None, None, "kg"
        ));
        assert!(typed_text_input_accepts(
            "unit", "12 k", None, None, None, "kg"
        ));
        assert!(!typed_text_input_accepts(
            "unit", "12 m", None, None, None, "kg"
        ));
        assert!(typed_text_input_accepts(
            "unit", "1.5 px", None, None, None, "px"
        ));
        assert!(!typed_text_input_accepts(
            "unit", "kg", None, None, None, "kg"
        ));
        assert!(typed_text_input_accepts(
            "unit", "12 stone", None, None, None, ""
        ));
        assert!(typed_text_input_accepts(
            "scientific",
            "1",
            None,
            None,
            None,
            ""
        ));
        assert!(typed_text_input_accepts(
            "scientific",
            "1e",
            None,
            None,
            None,
            ""
        ));
        assert!(typed_text_input_accepts(
            "scientific",
            "1.5e-3",
            None,
            None,
            None,
            ""
        ));
        assert!(typed_text_input_accepts(
            "scientific",
            "2E3",
            None,
            None,
            None,
            ""
        ));
        assert!(!typed_text_input_accepts(
            "scientific",
            "e3",
            None,
            None,
            None,
            ""
        ));
        assert!(!typed_text_input_accepts(
            "scientific",
            "1.5e3.5",
            None,
            None,
            None,
            ""
        ));
        assert!(!typed_text_input_accepts(
            "scientific",
            "1.5.2e3",
            None,
            None,
            None,
            ""
        ));
    }

    #[test]
    fn typed_phone_email_url_input_rejects_bad_characters_and_malformed_prefixes() {
        assert!(typed_text_input_accepts(
            "phone",
            "+1 (605) 555-01",
            None,
            None,
            None,
            ""
        ));
        assert!(!typed_text_input_accepts(
            "phone", "555-abc", None, None, None, ""
        ));
        assert!(!typed_text_input_accepts(
            "phone", "1+2", None, None, None, ""
        ));
        assert!(typed_text_input_accepts("email", "a", None, None, None, ""));
        assert!(typed_text_input_accepts(
            "email", "a@", None, None, None, ""
        ));
        assert!(typed_text_input_accepts(
            "email", "a@b.c", None, None, None, ""
        ));
        assert!(!typed_text_input_accepts(
            "email", "@b.c", None, None, None, ""
        ));
        assert!(!typed_text_input_accepts(
            "email", "a@@b.c", None, None, None, ""
        ));
        assert!(!typed_text_input_accepts(
            "email", "a@.b", None, None, None, ""
        ));
        assert!(!typed_text_input_accepts(
            "email", "a..b@c.d", None, None, None, ""
        ));
        assert!(typed_text_input_accepts(
            "url",
            "https://example.com/x",
            None,
            None,
            None,
            ""
        ));
        assert!(typed_text_input_accepts("url", "ht", None, None, None, ""));
        assert!(typed_text_input_accepts(
            "url",
            "example.com",
            None,
            None,
            None,
            ""
        ));
        assert!(!typed_text_input_accepts(
            "url",
            "ftp://example.com",
            None,
            None,
            None,
            ""
        ));
        assert!(!typed_text_input_accepts(
            "url",
            "exa mple.com",
            None,
            None,
            None,
            ""
        ));
    }

    #[test]
    fn typed_text_input_accepts_any_string_for_text_and_unknown_kinds() {
        for kind in ["text", "", "fancy"] {
            assert!(typed_text_input_accepts(
                kind,
                "anything 123 !@#",
                None,
                None,
                None,
                ""
            ));
        }
        assert!(typed_text_input_accepts(
            "number",
            "",
            Some(10.0),
            Some(20.0),
            None,
            ""
        ));
        assert_eq!(format_typed_number(5.0, None), "5");
        assert_eq!(format_typed_number(5.5, None), "5.5");
        assert_eq!(format_typed_number(5.256, Some(2)), "5.26");
    }

    fn batch4_surface(
        surface_id: &str,
        root_id: &str,
        components: serde_json::Value,
        data_ops: serde_json::Value,
    ) -> (A2uiSurfaceAdapter, A2uiSurfaceState) {
        let catalog = export_doofusdock_a2ui_catalog().unwrap();
        let mut adapter = A2uiSurfaceAdapter::new(catalog, vec![]).unwrap();
        let stream = [
            json!({
                "type": "createSurface",
                "version": "1.0",
                "surface_id": surface_id,
                "title": "Batch 4 test",
                "catalog_ids": ["basic_catalog"],
                "placement": { "mode": "docked" }
            })
            .to_string(),
            json!({
                "type": "updateComponents",
                "surface_id": surface_id,
                "root_id": root_id,
                "components": components
            })
            .to_string(),
            json!({
                "type": "updateDataModel",
                "surface_id": surface_id,
                "ops": data_ops
            })
            .to_string(),
        ]
        .join("\n");
        adapter.apply_jsonl_stream(&stream, None).unwrap();
        let surface = adapter.surface(surface_id).unwrap().clone();
        (adapter, surface)
    }

    fn batch4_text_field_surface(
        surface_id: &str,
        props: serde_json::Value,
        initial: &str,
    ) -> (A2uiSurfaceAdapter, A2uiSurfaceState) {
        batch4_surface(
            surface_id,
            "field",
            json!([{
                "id": "field",
                "catalog_id": "basic_catalog",
                "component_type": "TextField",
                "props": props
            }]),
            json!([{ "op": "set", "path": "/value", "value": initial }]),
        )
    }

    fn batch4_click_pointer_at(
        egui_ctx: &egui::Context,
        surface: &A2uiSurfaceState,
        pos: egui::Pos2,
    ) -> Vec<A2uiWidgetEvent> {
        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(400.0, 300.0));
        run_frame(
            egui_ctx,
            egui::RawInput {
                screen_rect: Some(screen),
                focused: true,
                ..Default::default()
            },
            |ui| {
                render_a2ui_surface(ui, surface, None, None);
            },
        );
        let mut events = Vec::new();
        for pressed in [true, false] {
            let input = egui::RawInput {
                screen_rect: Some(screen),
                focused: true,
                events: vec![
                    egui::Event::PointerMoved(pos),
                    egui::Event::PointerButton {
                        pos,
                        button: egui::PointerButton::Primary,
                        pressed,
                        modifiers: egui::Modifiers::NONE,
                    },
                ],
                ..Default::default()
            };
            let mut report = A2uiRenderReport::default();
            run_frame(egui_ctx, input, |ui| {
                report = render_a2ui_surface(ui, surface, None, None);
            });
            events.append(&mut report.events);
        }
        events
    }

    /// Click past the end of the field's short initial value so the cursor
    /// lands at the end of the text.
    fn batch4_focus_field(egui_ctx: &egui::Context, surface: &A2uiSurfaceState) {
        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(400.0, 300.0));
        let mut field_rect = Rect::NOTHING;
        run_frame(
            egui_ctx,
            egui::RawInput {
                screen_rect: Some(screen),
                focused: true,
                ..Default::default()
            },
            |ui| {
                render_a2ui_surface(ui, surface, None, None);
                field_rect = ui.min_rect();
            },
        );
        let pos = egui::pos2(field_rect.right() - 4.0, field_rect.center().y);
        let _ = batch4_click_pointer_at(egui_ctx, surface, pos);
    }

    fn batch4_type_text(
        egui_ctx: &egui::Context,
        surface: &A2uiSurfaceState,
        text: &str,
    ) -> Vec<A2uiWidgetEvent> {
        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(400.0, 300.0));
        let mut report = A2uiRenderReport::default();
        run_frame(
            egui_ctx,
            egui::RawInput {
                screen_rect: Some(screen),
                focused: true,
                events: vec![egui::Event::Text(text.to_owned())],
                ..Default::default()
            },
            |ui| {
                report = render_a2ui_surface(ui, surface, None, None);
            },
        );
        report.events
    }

    fn batch4_text_shape_centers(
        egui_ctx: &egui::Context,
        surface: &A2uiSurfaceState,
    ) -> Vec<(String, egui::Pos2)> {
        let screen = Rect::from_min_size(egui::pos2(0.0, 0.0), vec2(400.0, 300.0));
        let mut out = egui_ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(screen),
                ..Default::default()
            },
            |ui| {
                render_a2ui_surface(ui, surface, None, None);
            },
        );
        let centers: Vec<(String, egui::Pos2)> = out
            .shapes
            .iter()
            .filter_map(|clipped| match &clipped.shape {
                egui::Shape::Text(shape) => Some((
                    shape.galley.job.text.clone(),
                    shape.visual_bounding_rect().center(),
                )),
                _ => None,
            })
            .collect();
        out.textures_delta.clear();
        centers
    }

    #[test]
    fn numeric_text_field_typing_rejects_letters_and_patches_digits() {
        let egui_ctx = egui::Context::default();
        let (_adapter, surface) = batch4_text_field_surface(
            "numeric_typing",
            json!({
                "value": { "@path": "/value" },
                "placeholder": "Amount",
                "input_type": "number"
            }),
            "12",
        );
        batch4_focus_field(&egui_ctx, &surface);
        let rejected = batch4_type_text(&egui_ctx, &surface, "a");
        assert!(
            rejected.is_empty(),
            "typing a letter into a numeric field must emit no patch, got {rejected:?}"
        );
        let patched = batch4_type_text(&egui_ctx, &surface, "3");
        assert_eq!(
            patched,
            [A2uiWidgetEvent::DataPatch {
                path: "/value".into(),
                value: json!("123"),
            }]
        );
    }

    #[test]
    fn percent_text_field_rejects_out_of_range_value_while_typing() {
        let egui_ctx = egui::Context::default();
        let (_adapter, surface) = batch4_text_field_surface(
            "percent_typing",
            json!({
                "value": { "@path": "/value" },
                "placeholder": "Percent",
                "input_type": "percent"
            }),
            "99",
        );
        batch4_focus_field(&egui_ctx, &surface);
        let rejected = batch4_type_text(&egui_ctx, &surface, "9");
        assert!(
            rejected.is_empty(),
            "typing 9 onto 99 must not patch a percent field to 999, got {rejected:?}"
        );
    }

    #[test]
    fn email_text_field_rejects_leading_at_sign_and_patches_a_valid_address() {
        let egui_ctx = egui::Context::default();
        let (_adapter, surface) = batch4_text_field_surface(
            "email_typing",
            json!({
                "value": { "@path": "/value" },
                "placeholder": "Email",
                "input_type": "email"
            }),
            "",
        );
        batch4_focus_field(&egui_ctx, &surface);
        let rejected = batch4_type_text(&egui_ctx, &surface, "@");
        assert!(
            rejected.is_empty(),
            "a leading @ must not patch an email field, got {rejected:?}"
        );
        let patched = batch4_type_text(&egui_ctx, &surface, "a@b.c");
        assert_eq!(
            patched,
            [A2uiWidgetEvent::DataPatch {
                path: "/value".into(),
                value: json!("a@b.c"),
            }]
        );
    }

    #[test]
    fn spinbox_step_buttons_patch_by_step_and_clamp_at_max() {
        let egui_ctx = egui::Context::default();
        let (_adapter, surface) = batch4_text_field_surface(
            "spinbox_steps",
            json!({
                "value": { "@path": "/value" },
                "input_type": "spinbox",
                "step": 2.0,
                "max": 6.0
            }),
            "5",
        );
        let centers = batch4_text_shape_centers(&egui_ctx, &surface);
        let plus = centers
            .iter()
            .find(|(text, _)| text == "+")
            .map(|(_, pos)| *pos)
            .expect("spinbox + button paints a + label");
        let minus = centers
            .iter()
            .find(|(text, _)| text == "-")
            .map(|(_, pos)| *pos)
            .expect("spinbox - button paints a - label");
        // 5 + 2 = 7 clamps to max 6; 5 - 2 = 3 needs no clamp.
        let up = batch4_click_pointer_at(&egui_ctx, &surface, plus);
        assert_eq!(
            up,
            [A2uiWidgetEvent::DataPatch {
                path: "/value".into(),
                value: json!("6"),
            }]
        );
        let down = batch4_click_pointer_at(&egui_ctx, &surface, minus);
        assert_eq!(
            down,
            [A2uiWidgetEvent::DataPatch {
                path: "/value".into(),
                value: json!("3"),
            }]
        );
    }
}
