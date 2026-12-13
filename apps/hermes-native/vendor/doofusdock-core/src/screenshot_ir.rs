//! Native Rust Intermediate Representation (`ScreenshotCompilerIr`) for the
//! Two-Pass Screenshot-to-App compiler pipeline.
//!
//! Pass 1 produces a strictly typed JSON `ScreenshotCompilerIr` describing visual
//! materials, relative layout topology, typed controls with OCR/visual initial
//! state, and domain engine bindings. Pass 2 lowers it deterministically into
//! native `ThemeIr`, `LayoutIr`, `ApplicationIr`, and `CompiledApplicationHost`.

use crate::lighting::{LightingEnvironment, ProceduralMaterialSpec};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_IR_DEPTH: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum DomainEngineType {
    WebAudioPlayer,
    SynthInstrument,
    SystemMonitor,
    MediaBrowser,
    CustomSandbox,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum AppArchetype {
    #[serde(alias = "skeuomorphic-media-player")]
    SkieuomorphicMediaPlayer,
    RetroTracker,
    UtilityDashboard,
    DawPlugin,
    SystemWidget,
}

fn default_meta_version() -> String {
    "1.0.0".to_owned()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CompilerQualityMode {
    Fast,
    #[default]
    Balanced,
    HighFidelity,
    MaximumFidelity,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct CompilerMeta {
    pub app_id: String,
    pub title: String,
    pub archetype: AppArchetype,
    pub domain_engine: DomainEngineType,
    #[serde(default = "default_meta_version")]
    pub version: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub menu_items: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub brand_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_dimensions: Option<[u32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference_image_path: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ColorPalette {
    pub bg_base: String,
    pub bg_surface: String,
    pub border_dark: String,
    pub border_light: String,
    pub accent_primary: String,
    pub accent_glow: String,
    pub text_primary: String,
    pub text_dim: String,
    pub phosphor_active: String,
    pub phosphor_inactive: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SurfaceTopology {
    RaisedConvex,
    RecessedConcave,
    Flat,
    WindowChrome,
}

fn default_one_f64() -> f64 {
    1.0
}

fn default_none_str() -> String {
    "none".to_owned()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct MaterialShader {
    pub id: String,
    pub topology: SurfaceTopology,
    pub gradient_type: String,
    #[serde(default)]
    pub gradient_stops: Vec<String>,
    #[serde(default = "default_one_f64")]
    pub bevel_width_px: f64,
    #[serde(default = "default_none_str")]
    pub box_shadow_style: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub corner_radius_px: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub border_width_px: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inner_shadow_depth_px: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub highlight_opacity: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grain_opacity: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub metallic_sheen: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture_asset_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture_opacity: Option<f32>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct TypographyStyle {
    pub font_family: String,
    pub base_size_px: f64,
    #[serde(default)]
    pub letter_spacing_px: f64,
    #[serde(default = "default_none_str")]
    pub text_transform: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct MicroTextures {
    #[serde(default)]
    pub scanlines: bool,
    #[serde(default)]
    pub noise_opacity: f64,
    #[serde(default)]
    pub grid_overlay: bool,
    #[serde(default)]
    pub led_matrix_mask: bool,
}

/// Compiler inference provenance entry preserving source method and calibration confidence.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct InferredVisualProperty {
    pub property: String,
    pub source: String,
    pub confidence: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct DesignTokens {
    pub palette: ColorPalette,
    pub surface_materials: Vec<MaterialShader>,
    pub typography: BTreeMap<String, TypographyStyle>,
    #[serde(default)]
    pub micro_textures: MicroTextures,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_scale: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel_padding_px: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub panel_gap_px: Option<f32>,
    #[serde(default)]
    pub measured_from_reference: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lighting: Option<LightingEnvironment>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub sdf_materials: BTreeMap<String, ProceduralMaterialSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inferred_provenance: Vec<InferredVisualProperty>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SelectOption {
    pub label: String,
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct GroupedListItem {
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meta: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct GroupedListSection {
    pub header: String,
    pub items: Vec<GroupedListItem>,
}

fn default_hundred_f64() -> f64 {
    100.0
}

fn default_ten_u32() -> u32 {
    10
}

fn default_medium_str() -> String {
    "medium".to_owned()
}

fn default_two_f64() -> f64 {
    2.0
}

fn default_twenty_f64() -> f64 {
    20.0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum WidgetControl {
    #[serde(rename_all = "camelCase")]
    TransportButton {
        id: String,
        label: String,
        binding_key: String,
        action: String,
        #[serde(default)]
        initial_state: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        glyph: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        width_px: Option<f32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        height_px: Option<f32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        style_variant: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        accent_hex: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    ToggleButton {
        id: String,
        label: String,
        binding_key: String,
        initial_value: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        active_color: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        style_variant: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        glyph: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        width_px: Option<f32>,
    },
    #[serde(rename_all = "camelCase")]
    SliderFader {
        id: String,
        label: String,
        binding_key: String,
        orientation: String,
        min: f64,
        max: f64,
        #[serde(default = "default_one_f64")]
        step: f64,
        initial_value: f64,
        #[serde(default)]
        unit: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        style_variant: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        height_px: Option<f32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        track_width_px: Option<f32>,
    },
    #[serde(rename_all = "camelCase")]
    Scrubber {
        id: String,
        label: String,
        binding_key: String,
        #[serde(default)]
        min: f64,
        #[serde(default = "default_hundred_f64")]
        max: f64,
        #[serde(default)]
        initial_value: f64,
    },
    #[serde(rename_all = "camelCase")]
    DropdownSelect {
        id: String,
        label: String,
        binding_key: String,
        options: Vec<SelectOption>,
        initial_value: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        width_px: Option<f32>,
    },
    #[serde(rename_all = "camelCase")]
    LedClock {
        id: String,
        label: String,
        binding_key: String,
        format: String,
        initial_value: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        metadata_line: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    SpectrumAnalyzer {
        id: String,
        label: String,
        binding_key: String,
        #[serde(default = "default_ten_u32")]
        bands: u32,
        #[serde(default = "default_medium_str")]
        falloff_speed: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bar_cap_color: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        style_variant: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        secondary_color: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subtitle: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    OscilloscopeSpline {
        id: String,
        label: String,
        binding_key: String,
        #[serde(default = "default_two_f64")]
        line_width_px: f64,
        line_color: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        style_variant: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        secondary_color: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subtitle: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    PlaylistTable {
        id: String,
        label: String,
        binding_key: String,
        columns: Vec<String>,
        initial_rows: Vec<BTreeMap<String, String>>,
        #[serde(default)]
        selected_index: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        total_items_label: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        footer_status: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    TextMarquee {
        id: String,
        label: String,
        binding_key: String,
        initial_text: String,
        #[serde(default = "default_twenty_f64")]
        scroll_speed_px: f64,
    },
    #[serde(rename_all = "camelCase")]
    Viewport3d {
        id: String,
        label: String,
        binding_key: String,
        preset: String,
        #[serde(default)]
        turntable_angle_deg: f32,
        background_hex: String,
        accent_hex: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        secondary_hex: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        overlay_labels: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        backdrop_asset_path: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        backdrop_opacity: Option<f32>,
    },
    #[serde(rename_all = "camelCase")]
    SegmentedControl {
        id: String,
        label: String,
        binding_key: String,
        options: Vec<String>,
        #[serde(default)]
        selected_index: usize,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        style_variant: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        accent_hex: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    ChipFilter {
        id: String,
        label: String,
        binding_key: String,
        chips: Vec<String>,
        #[serde(default)]
        active_chips: Vec<String>,
        #[serde(default = "default_true")]
        multi_select: bool,
    },
    #[serde(rename_all = "camelCase")]
    SliderBar {
        id: String,
        label: String,
        binding_key: String,
        min: f64,
        max: f64,
        initial_value: f64,
        #[serde(default)]
        unit: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        style_variant: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        accent_hex: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        secondary_hex: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    MeterGauge {
        id: String,
        label: String,
        binding_key: String,
        initial_value: f64,
        peak_value: f64,
        #[serde(default = "default_sixteen_u32")]
        segments: u32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        orientation: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        readout_text: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        accent_hex: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        secondary_hex: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    SparklineCard {
        id: String,
        label: String,
        binding_key: String,
        title: String,
        value_label: String,
        samples: Vec<f32>,
        #[serde(default)]
        selected: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        group_key: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        accent_hex: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    PianoKeyboard {
        id: String,
        label: String,
        binding_key: String,
        start_midi: u8,
        octaves: u8,
        #[serde(default)]
        active_notes: Vec<u8>,
        #[serde(default = "default_true")]
        show_octave_labels: bool,
    },
    #[serde(rename_all = "camelCase")]
    WheelControl {
        id: String,
        label: String,
        binding_key: String,
        initial_value: f64,
        #[serde(default)]
        spring_return: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        readout_text: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    GroupedList {
        id: String,
        label: String,
        binding_key: String,
        groups: Vec<GroupedListSection>,
        selected_item: String,
    },
    #[serde(rename_all = "camelCase")]
    ComboBox {
        id: String,
        label: String,
        binding_key: String,
        options: Vec<String>,
        initial_value: String,
        #[serde(default)]
        filter_text: String,
    },
    /// Generic canonical-widget control: screenshot-compiler mapping for any
    /// canonical UCM widget ID (pickers, compositions, extended widgets)
    /// without a bespoke IR variant per widget. Properties are the canonical
    /// contract properties, validated against the contract by consumers.
    #[serde(rename_all = "camelCase")]
    CanonicalWidget {
        id: String,
        label: String,
        binding_key: String,
        widget_id: String,
        #[serde(default)]
        properties: std::collections::BTreeMap<String, serde_json::Value>,
    },
}

fn default_sixteen_u32() -> u32 {
    16
}

impl WidgetControl {
    /// Canonical UCM widget capability for the source control variant.
    pub fn canonical_widget_capability_id(&self) -> Option<&'static str> {
        match self {
            Self::TransportButton { .. } => Some("ui.button"),
            Self::ToggleButton {
                style_variant: Some(style_variant),
                ..
            } if style_variant == "checkbox" => Some("ui.checkbox"),
            Self::ToggleButton { .. } => Some("ui.button"),
            Self::SliderFader { .. } | Self::Scrubber { .. } => Some("ui.slider"),
            Self::DropdownSelect { .. } => Some("ui.dropdown"),
            Self::SpectrumAnalyzer { .. } => Some("ui.audio.spectrum"),
            Self::OscilloscopeSpline { .. } => Some("ui.audio.oscilloscope"),
            Self::PlaylistTable { .. } => Some("ui.audio.playlist"),
            Self::LedClock { .. } => Some("ui.clock.readout"),
            Self::TextMarquee { .. } => Some("ui.text.marquee"),
            Self::Viewport3d { .. } => Some("ui.viewport_3d"),
            Self::SegmentedControl { .. } => Some("ui.segmented_control"),
            Self::ChipFilter { .. } => Some("ui.chip_filter"),
            Self::SliderBar { .. } => Some("ui.slider_bar"),
            Self::MeterGauge { .. } => Some("ui.meter_gauge"),
            Self::SparklineCard { .. } => Some("ui.sparkline_card"),
            Self::PianoKeyboard { .. } => Some("ui.piano_keyboard"),
            Self::WheelControl { .. } => Some("ui.wheel_control"),
            Self::GroupedList { .. } => Some("ui.grouped_list"),
            Self::ComboBox { .. } => Some("ui.combobox"),
            Self::CanonicalWidget { .. } => None,
        }
    }

    /// Owned canonical ID, including the generic `CanonicalWidget` variant.
    pub fn canonical_widget_capability_id_owned(&self) -> Option<String> {
        match self {
            Self::CanonicalWidget { widget_id, .. } => Some(widget_id.clone()),
            other => other.canonical_widget_capability_id().map(str::to_owned),
        }
    }

    /// Screenshot-compiler control for any canonical widget ID.
    pub fn canonical_widget(
        id: impl Into<String>,
        label: impl Into<String>,
        binding_key: impl Into<String>,
        widget_id: impl Into<String>,
        properties: std::collections::BTreeMap<String, serde_json::Value>,
    ) -> Self {
        Self::CanonicalWidget {
            id: id.into(),
            label: label.into(),
            binding_key: binding_key.into(),
            widget_id: widget_id.into(),
            properties,
        }
    }

    /// Lower source fields that have a matching typed property in the
    /// canonical widget contract. Unmapped visual/source metadata remains in
    /// the enclosing `ScreenshotCompilerIr` for lossless round-trips.
    pub fn canonical_widget_properties(
        &self,
    ) -> std::collections::BTreeMap<String, serde_json::Value> {
        use serde_json::{Value, json};
        let mut properties = std::collections::BTreeMap::new();
        let mut insert = |name: &str, value: Value| {
            properties.insert(name.to_owned(), value);
        };
        match self {
            Self::TransportButton {
                label,
                action,
                initial_state,
                width_px,
                height_px,
                ..
            } => {
                insert("label", json!(label));
                insert("action", json!({"action": action}));
                insert("pressed", json!(initial_state));
                if let Some(width) = width_px {
                    insert("width_px", json!(width));
                }
                if let Some(height) = height_px {
                    insert("height_px", json!(height));
                }
            }
            Self::ToggleButton {
                label,
                initial_value,
                style_variant,
                width_px,
                ..
            } => {
                insert("label", json!(label));
                if style_variant.as_deref() == Some("checkbox") {
                    insert("checked", json!(initial_value));
                } else {
                    insert("selected", json!(initial_value));
                    if let Some(width) = width_px {
                        insert("width_px", json!(width));
                    }
                }
            }
            Self::SliderFader {
                label,
                orientation,
                min,
                max,
                step,
                initial_value,
                unit,
                height_px,
                track_width_px,
                ..
            } => {
                insert("label", json!(label));
                insert("orientation", json!(orientation));
                insert("min", json!(min));
                insert("max", json!(max));
                insert("step", json!(step));
                insert("value", json!(initial_value));
                insert("unit", json!(unit));
                if let Some(height) = height_px {
                    insert("height_px", json!(height));
                }
                if let Some(width) = track_width_px {
                    insert("track_width_px", json!(width));
                }
            }
            Self::Scrubber {
                label,
                min,
                max,
                initial_value,
                ..
            } => {
                insert("label", json!(label));
                insert("min", json!(min));
                insert("max", json!(max));
                insert("value", json!(initial_value));
                insert("unit", json!("s"));
            }
            Self::DropdownSelect {
                label,
                options,
                initial_value,
                width_px,
                ..
            } => {
                insert("label", json!(label));
                insert("value", json!(initial_value));
                insert("options", json!(options));
                if let Some(width) = width_px {
                    insert("width_px", json!(width));
                }
            }
            Self::LedClock {
                format,
                initial_value,
                metadata_line,
                ..
            } => {
                insert("format", json!(format));
                insert("value", json!(initial_value));
                if let Some(line) = metadata_line {
                    insert("metadata_line", json!(line));
                }
            }
            Self::SpectrumAnalyzer {
                bands,
                falloff_speed,
                bar_cap_color,
                ..
            } => {
                insert("bands", json!(bands));
                insert("falloff_speed", json!(falloff_speed));
                if let Some(color) = bar_cap_color {
                    insert("bar_cap_color", json!(color));
                }
            }
            Self::OscilloscopeSpline {
                line_width_px,
                line_color,
                ..
            } => {
                insert("line_width_px", json!(line_width_px));
                insert("line_color", json!(line_color));
            }
            Self::PlaylistTable {
                columns,
                initial_rows,
                selected_index,
                total_items_label,
                footer_status,
                ..
            } => {
                insert("columns", json!(columns));
                insert("initial_rows", json!(initial_rows));
                insert("selected_index", json!(selected_index));
                if let Some(label) = total_items_label {
                    insert("total_items_label", json!(label));
                }
                if let Some(status) = footer_status {
                    insert("footer_status", json!(status));
                }
            }
            Self::TextMarquee {
                initial_text,
                scroll_speed_px,
                ..
            } => {
                insert("text", json!(initial_text));
                insert("scroll_speed_px", json!(scroll_speed_px));
            }
            Self::Viewport3d {
                preset,
                turntable_angle_deg,
                background_hex,
                accent_hex,
                ..
            } => {
                insert("preset", json!(preset));
                insert("turntable_angle_deg", json!(turntable_angle_deg));
                insert("background_hex", json!(background_hex));
                insert("accent_hex", json!(accent_hex));
            }
            Self::SegmentedControl {
                label,
                options,
                selected_index,
                ..
            } => {
                // The IR label is the widget's accessible name; the render
                // itself only receives the option texts.
                insert("accessible_name", json!(label));
                insert("options", json!(options));
                insert("selected_index", json!(selected_index));
                insert("enabled", json!(true));
            }
            Self::ChipFilter {
                label,
                chips,
                active_chips,
                multi_select,
                ..
            } => {
                insert("accessible_name", json!(label));
                insert("chips", json!(chips));
                insert("active_chips", json!(active_chips));
                insert("multi_select", json!(multi_select));
            }
            Self::SliderBar {
                label,
                min,
                max,
                initial_value,
                unit,
                ..
            } => {
                insert("label", json!(label));
                insert("value", json!(initial_value));
                insert("min", json!(min));
                insert("max", json!(max));
                insert("unit", json!(unit));
            }
            Self::MeterGauge {
                label,
                initial_value,
                peak_value,
                segments,
                ..
            } => {
                insert("label", json!(label));
                insert("value", json!(initial_value));
                insert("peak_value", json!(peak_value));
                insert("segments", json!(segments));
            }
            Self::SparklineCard {
                title,
                value_label,
                samples,
                ..
            } => {
                insert("title", json!(title));
                insert("value_label", json!(value_label));
                insert("samples", json!(samples));
            }
            Self::PianoKeyboard {
                start_midi,
                octaves,
                active_notes,
                ..
            } => {
                insert("start_midi", json!(start_midi));
                insert("octaves", json!(octaves));
                insert("active_notes", json!(active_notes));
            }
            Self::WheelControl {
                label,
                initial_value,
                spring_return,
                ..
            } => {
                insert("accessible_name", json!(label));
                insert("label", json!(label));
                insert("value", json!(initial_value));
                insert("spring_return", json!(spring_return));
            }
            Self::GroupedList {
                groups,
                selected_item,
                ..
            } => {
                insert("groups", json!(groups));
                insert("selected_item", json!(selected_item));
            }
            Self::ComboBox {
                label,
                options,
                initial_value,
                filter_text,
                ..
            } => {
                insert("accessible_name", json!(label));
                insert("label", json!(label));
                insert("value", json!(initial_value));
                insert("options", json!(options));
                insert("filter_text", json!(filter_text));
            }
            Self::CanonicalWidget {
                label,
                properties: declared,
                ..
            } => {
                insert("accessible_name", json!(label));
                insert("label", json!(label));
                for (name, value) in declared {
                    insert(name, value.clone());
                }
            }
        }
        properties
    }

    pub fn id(&self) -> &str {
        match self {
            Self::TransportButton { id, .. }
            | Self::ToggleButton { id, .. }
            | Self::SliderFader { id, .. }
            | Self::Scrubber { id, .. }
            | Self::DropdownSelect { id, .. }
            | Self::LedClock { id, .. }
            | Self::SpectrumAnalyzer { id, .. }
            | Self::OscilloscopeSpline { id, .. }
            | Self::PlaylistTable { id, .. }
            | Self::TextMarquee { id, .. }
            | Self::Viewport3d { id, .. }
            | Self::SegmentedControl { id, .. }
            | Self::ChipFilter { id, .. }
            | Self::SliderBar { id, .. }
            | Self::MeterGauge { id, .. }
            | Self::SparklineCard { id, .. }
            | Self::PianoKeyboard { id, .. }
            | Self::WheelControl { id, .. }
            | Self::GroupedList { id, .. }
            | Self::ComboBox { id, .. }
            | Self::CanonicalWidget { id, .. } => id,
        }
    }

    pub fn label(&self) -> &str {
        match self {
            Self::TransportButton { label, .. }
            | Self::ToggleButton { label, .. }
            | Self::SliderFader { label, .. }
            | Self::Scrubber { label, .. }
            | Self::DropdownSelect { label, .. }
            | Self::LedClock { label, .. }
            | Self::SpectrumAnalyzer { label, .. }
            | Self::OscilloscopeSpline { label, .. }
            | Self::PlaylistTable { label, .. }
            | Self::TextMarquee { label, .. }
            | Self::Viewport3d { label, .. }
            | Self::SegmentedControl { label, .. }
            | Self::ChipFilter { label, .. }
            | Self::SliderBar { label, .. }
            | Self::MeterGauge { label, .. }
            | Self::SparklineCard { label, .. }
            | Self::PianoKeyboard { label, .. }
            | Self::WheelControl { label, .. }
            | Self::GroupedList { label, .. }
            | Self::ComboBox { label, .. }
            | Self::CanonicalWidget { label, .. } => label,
        }
    }

    pub fn binding_key(&self) -> &str {
        match self {
            Self::TransportButton { binding_key, .. }
            | Self::ToggleButton { binding_key, .. }
            | Self::SliderFader { binding_key, .. }
            | Self::Scrubber { binding_key, .. }
            | Self::DropdownSelect { binding_key, .. }
            | Self::LedClock { binding_key, .. }
            | Self::SpectrumAnalyzer { binding_key, .. }
            | Self::OscilloscopeSpline { binding_key, .. }
            | Self::PlaylistTable { binding_key, .. }
            | Self::TextMarquee { binding_key, .. }
            | Self::Viewport3d { binding_key, .. }
            | Self::SegmentedControl { binding_key, .. }
            | Self::ChipFilter { binding_key, .. }
            | Self::SliderBar { binding_key, .. }
            | Self::MeterGauge { binding_key, .. }
            | Self::SparklineCard { binding_key, .. }
            | Self::PianoKeyboard { binding_key, .. }
            | Self::WheelControl { binding_key, .. }
            | Self::GroupedList { binding_key, .. }
            | Self::ComboBox { binding_key, .. }
            | Self::CanonicalWidget { binding_key, .. } => binding_key,
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_min_w() -> f64 {
    200.0
}

fn default_min_h() -> f64 {
    100.0
}

fn default_four_f64() -> f64 {
    4.0
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct CompilerTabDescriptor {
    pub title: String,
    pub node: CompilerLayoutNode,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum CompilerLayoutNode {
    #[serde(rename_all = "camelCase")]
    Panel {
        id: String,
        title: String,
        surface_material_id: String,
        #[serde(default = "default_true")]
        collapsible: bool,
        #[serde(default = "default_true")]
        shadeable: bool,
        #[serde(default)]
        closable: bool,
        #[serde(default)]
        default_collapsed: bool,
        #[serde(default = "default_min_w")]
        min_width: f64,
        #[serde(default = "default_min_h")]
        min_height: f64,
        #[serde(default = "default_true")]
        show_header: bool,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        menu_items: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        brand_title: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        header_right_text: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        footer_widgets: Vec<WidgetControl>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        footer_status: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        style_variant: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subtitle: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        header_badges: Vec<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        header_widgets: Vec<WidgetControl>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        brand_glow_hex: Option<String>,
        children: Vec<CompilerLayoutNode>,
    },
    #[serde(rename_all = "camelCase")]
    Split {
        id: String,
        direction: String,
        sizes: Vec<f64>,
        children: Vec<CompilerLayoutNode>,
    },
    #[serde(rename_all = "camelCase")]
    Tabs {
        id: String,
        #[serde(default)]
        active_tab_index: usize,
        #[serde(default = "default_true")]
        chrome_controls: bool,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        surface_material_id: Option<String>,
        tabs: Vec<CompilerTabDescriptor>,
    },
    #[serde(rename_all = "camelCase")]
    Grid {
        id: String,
        columns: usize,
        #[serde(default = "default_four_f64")]
        gap_px: f64,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        scale_labels: Vec<String>,
        children: Vec<CompilerLayoutNode>,
    },
    #[serde(rename_all = "camelCase")]
    Viewport {
        id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        surface_material_id: Option<String>,
        widget: WidgetControl,
    },
    #[serde(rename_all = "camelCase")]
    WidgetCluster {
        id: String,
        layout_direction: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        surface_material_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        gap_px: Option<f64>,
        widgets: Vec<WidgetControl>,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct SignalNode {
    pub id: String,
    #[serde(rename = "type")]
    pub node_type: String,
    #[serde(default)]
    pub params: BTreeMap<String, Value>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct FileIngestionSpec {
    pub accepted_mime_types: Vec<String>,
    #[serde(default = "default_true")]
    pub auto_play_on_drop: bool,
    pub target_binding_key: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct DomainEngineSpec {
    pub engine_type: DomainEngineType,
    #[serde(default)]
    pub signal_graph: Vec<SignalNode>,
    pub state_store_keys: Vec<String>,
    #[serde(default)]
    pub ocr_seed_data: BTreeMap<String, String>,
    pub file_ingestion: FileIngestionSpec,
}

/// Pixel bounds measured in the reference image. Runtime rendering scales these
/// bounds from the reference canvas into the current app viewport.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ReferenceBoundsPx {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct ScreenshotCompilerIr {
    pub meta: CompilerMeta,
    pub design_tokens: DesignTokens,
    pub layout_tree: CompilerLayoutNode,
    pub domain_engine_spec: DomainEngineSpec,
    /// Optional exact component geometry keyed by layout-node or widget id.
    /// Missing entries retain the relative layout behavior for compatibility.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub reference_bounds_px: BTreeMap<String, ReferenceBoundsPx>,
}

impl ScreenshotCompilerIr {
    pub fn from_json(raw: &str) -> Result<Self, String> {
        let ir: Self = serde_json::from_str(raw)
            .map_err(|e| format!("Invalid ScreenshotCompilerIr JSON: {e}"))?;
        ir.validate()?;
        Ok(ir)
    }

    pub fn validate(&self) -> Result<(), String> {
        if self.meta.app_id.is_empty()
            || !self
                .meta
                .app_id
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        {
            return Err(format!(
                "Invalid meta.appId '{}'; must match ^[a-z0-9-]+$.",
                self.meta.app_id
            ));
        }
        if self.meta.title.trim().is_empty() {
            return Err("meta.title cannot be empty.".into());
        }

        let pal = &self.design_tokens.palette;
        for (name, hex) in [
            ("bgBase", &pal.bg_base),
            ("bgSurface", &pal.bg_surface),
            ("borderDark", &pal.border_dark),
            ("borderLight", &pal.border_light),
            ("accentPrimary", &pal.accent_primary),
            ("accentGlow", &pal.accent_glow),
            ("textPrimary", &pal.text_primary),
            ("textDim", &pal.text_dim),
            ("phosphorActive", &pal.phosphor_active),
            ("phosphorInactive", &pal.phosphor_inactive),
        ] {
            if !is_hex_rgb(hex) {
                return Err(format!(
                    "Invalid #RRGGBB color for palette.{name}: '{hex}'."
                ));
            }
        }
        if !(0.0..=1.0).contains(&self.design_tokens.micro_textures.noise_opacity) {
            return Err("microTextures.noiseOpacity must be in [0.0, 1.0].".into());
        }
        let mut mat_ids = BTreeSet::new();
        for mat in &self.design_tokens.surface_materials {
            if mat.id.trim().is_empty() || !mat_ids.insert(mat.id.as_str()) {
                return Err(format!(
                    "Invalid or duplicate surfaceMaterial id '{}'.",
                    mat.id
                ));
            }
            if !mat.bevel_width_px.is_finite() || mat.bevel_width_px < 0.0 {
                return Err(format!(
                    "surfaceMaterial '{}' bevelWidthPx must be finite and non-negative.",
                    mat.id
                ));
            }
            if let Some(ref tex_path) = mat.texture_asset_path {
                validate_relative_asset_path(
                    &format!("surfaceMaterial '{}'.textureAssetPath", mat.id),
                    tex_path,
                )?;
            }
            if let Some(op) = mat.texture_opacity
                && (!op.is_finite() || !(0.0..=1.0).contains(&op))
            {
                return Err(format!(
                    "surfaceMaterial '{}' textureOpacity must be within 0.0..=1.0.",
                    mat.id
                ));
            }
        }
        for (key, style) in &self.design_tokens.typography {
            if !style.base_size_px.is_finite() || style.base_size_px < 1.0 {
                return Err(format!(
                    "typography.{key}.baseSizePx must be finite and >= 1.0."
                ));
            }
        }

        let mut seen_nodes = BTreeSet::new();
        let mut seen_widgets = BTreeSet::new();
        validate_node(
            &self.layout_tree,
            &mat_ids,
            &mut seen_nodes,
            &mut seen_widgets,
            0,
        )?;
        if let Some([reference_width, reference_height]) = self.meta.reference_dimensions {
            for (id, bounds) in &self.reference_bounds_px {
                if !seen_nodes.contains(id) && !seen_widgets.contains(id) {
                    return Err(format!(
                        "referenceBoundsPx contains unknown layout/widget id '{id}'."
                    ));
                }
                if ![bounds.x, bounds.y, bounds.width, bounds.height]
                    .into_iter()
                    .all(f32::is_finite)
                    || bounds.x < 0.0
                    || bounds.y < 0.0
                    || bounds.width <= 0.0
                    || bounds.height <= 0.0
                    || bounds.x + bounds.width > reference_width as f32
                    || bounds.y + bounds.height > reference_height as f32
                {
                    return Err(format!(
                        "referenceBoundsPx['{id}'] must be finite, positive, and inside the {}x{} reference canvas.",
                        reference_width, reference_height
                    ));
                }
            }
        } else if !self.reference_bounds_px.is_empty() {
            return Err("referenceBoundsPx requires meta.referenceDimensions.".into());
        }
        Ok(())
    }

    pub fn collect_widgets(&self) -> Vec<&WidgetControl> {
        let mut out = Vec::new();
        collect_node_widgets(&self.layout_tree, &mut out);
        out
    }
}

fn is_hex_rgb(hex: &str) -> bool {
    let bytes = hex.as_bytes();
    bytes.len() == 7 && bytes[0] == b'#' && bytes[1..].iter().all(|b| b.is_ascii_hexdigit())
}

fn validate_relative_asset_path(field: &str, path: &str) -> Result<(), String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(format!("{field} cannot be empty."));
    }
    if trimmed.starts_with('/') || trimmed.starts_with('\\') || trimmed.contains(':') {
        return Err(format!(
            "{field} '{trimmed}' must be a package-relative path."
        ));
    }
    if trimmed
        .split(['/', '\\'])
        .any(|seg| seg == ".." || seg.is_empty())
    {
        return Err(format!(
            "{field} '{trimmed}' cannot contain parent traversal or empty path segments."
        ));
    }
    Ok(())
}

fn validate_widget(
    widget: &WidgetControl,
    seen_widgets: &mut BTreeSet<String>,
) -> Result<(), String> {
    if widget.id().trim().is_empty() || !seen_widgets.insert(widget.id().to_owned()) {
        return Err(format!("Duplicate or empty widget id '{}'.", widget.id()));
    }
    if widget.binding_key().trim().is_empty() {
        return Err(format!(
            "Widget '{}' requires a non-empty bindingKey.",
            widget.id()
        ));
    }
    match widget {
        WidgetControl::SliderFader {
            min,
            max,
            step,
            initial_value,
            orientation,
            track_width_px,
            ..
        } => {
            if orientation != "horizontal" && orientation != "vertical" {
                return Err(format!(
                    "Slider '{}' has invalid orientation '{orientation}'.",
                    widget.id()
                ));
            }
            if !min.is_finite()
                || !max.is_finite()
                || !step.is_finite()
                || !initial_value.is_finite()
                || min >= max
            {
                return Err(format!(
                    "Slider '{}' has invalid range [{min}, {max}].",
                    widget.id()
                ));
            }
            if track_width_px
                .is_some_and(|width| !width.is_finite() || !(1.0..=32.0).contains(&width))
            {
                return Err(format!(
                    "Slider '{}' trackWidthPx must be finite and within 1..=32.",
                    widget.id()
                ));
            }
        }
        WidgetControl::Scrubber {
            min,
            max,
            initial_value,
            ..
        } => {
            if !min.is_finite() || !max.is_finite() || !initial_value.is_finite() || min >= max {
                return Err(format!("Scrubber '{}' has invalid bounds.", widget.id()));
            }
        }
        WidgetControl::SpectrumAnalyzer { bands, .. } if *bands == 0 || *bands > 128 => {
            return Err(format!(
                "SpectrumAnalyzer '{}' bands ({bands}) must be 1..=128.",
                widget.id()
            ));
        }
        WidgetControl::OscilloscopeSpline { line_color, .. } if !is_hex_rgb(line_color) => {
            return Err(format!(
                "OscilloscopeSpline '{}' lineColor must be #RRGGBB.",
                widget.id()
            ));
        }
        WidgetControl::Viewport3d {
            background_hex,
            accent_hex,
            turntable_angle_deg,
            backdrop_asset_path,
            backdrop_opacity,
            ..
        } => {
            if !is_hex_rgb(background_hex) || !is_hex_rgb(accent_hex) {
                return Err(format!(
                    "Viewport3d '{}' colors must be #RRGGBB.",
                    widget.id()
                ));
            }
            if !turntable_angle_deg.is_finite() || !(-3600.0..=3600.0).contains(turntable_angle_deg)
            {
                return Err(format!(
                    "Viewport3d '{}' turntableAngleDeg out of range.",
                    widget.id()
                ));
            }
            if let Some(rel) = backdrop_asset_path {
                validate_relative_asset_path(
                    &format!("Viewport3d '{}'.backdropAssetPath", widget.id()),
                    rel,
                )?;
            }
            if let Some(op) = backdrop_opacity
                && (!op.is_finite() || !(0.0..=1.0).contains(op))
            {
                return Err(format!(
                    "Viewport3d '{}' backdropOpacity must be within 0.0..=1.0.",
                    widget.id()
                ));
            }
        }
        WidgetControl::SegmentedControl {
            options,
            selected_index,
            ..
        } => {
            if options.is_empty() || options.len() > 64 {
                return Err(format!(
                    "SegmentedControl '{}' options count must be 1..=64.",
                    widget.id()
                ));
            }
            if *selected_index >= options.len() {
                return Err(format!(
                    "SegmentedControl '{}' selectedIndex ({selected_index}) out of bounds.",
                    widget.id()
                ));
            }
        }
        WidgetControl::SliderBar {
            min,
            max,
            initial_value,
            ..
        } => {
            if !min.is_finite() || !max.is_finite() || !initial_value.is_finite() || min >= max {
                return Err(format!(
                    "SliderBar '{}' has invalid range [{min}, {max}].",
                    widget.id()
                ));
            }
        }
        WidgetControl::MeterGauge {
            initial_value,
            peak_value,
            segments,
            ..
        } => {
            if !(0.0..=1.0).contains(initial_value) || !(0.0..=1.0).contains(peak_value) {
                return Err(format!(
                    "MeterGauge '{}' values must be within 0.0..=1.0.",
                    widget.id()
                ));
            }
            if !(4..=32).contains(segments) {
                return Err(format!(
                    "MeterGauge '{}' segments ({segments}) must be within 4..=32.",
                    widget.id()
                ));
            }
        }
        WidgetControl::PianoKeyboard {
            start_midi,
            octaves,
            ..
        } => {
            if *start_midi > 127 || !(1..=3).contains(octaves) {
                return Err(format!(
                    "PianoKeyboard '{}' startMidi/octaves out of UCM range.",
                    widget.id()
                ));
            }
        }
        WidgetControl::WheelControl { initial_value, .. }
            if !(-1.0..=1.0).contains(initial_value) =>
        {
            return Err(format!(
                "WheelControl '{}' initialValue must be within -1.0..=1.0.",
                widget.id()
            ));
        }
        _ => {}
    }
    Ok(())
}

fn validate_node(
    node: &CompilerLayoutNode,
    mat_ids: &BTreeSet<&str>,
    seen_nodes: &mut BTreeSet<String>,
    seen_widgets: &mut BTreeSet<String>,
    depth: usize,
) -> Result<(), String> {
    if depth >= MAX_IR_DEPTH {
        return Err(format!(
            "layoutTree depth exceeds MAX_IR_DEPTH ({MAX_IR_DEPTH})."
        ));
    }
    match node {
        CompilerLayoutNode::Panel {
            id,
            surface_material_id,
            min_width,
            min_height,
            header_widgets,
            footer_widgets,
            children,
            ..
        } => {
            if id.trim().is_empty() || !seen_nodes.insert(id.clone()) {
                return Err(format!("Duplicate or empty layout node id '{id}'."));
            }
            if !mat_ids.is_empty() && !mat_ids.contains(surface_material_id.as_str()) {
                return Err(format!(
                    "Panel '{id}' references unknown surfaceMaterialId '{surface_material_id}'."
                ));
            }
            if !min_width.is_finite()
                || !min_height.is_finite()
                || *min_width < 0.0
                || *min_height < 0.0
            {
                return Err(format!("Panel '{id}' has invalid min dimensions."));
            }
            for w in header_widgets {
                validate_widget(w, seen_widgets)?;
            }
            for w in footer_widgets {
                validate_widget(w, seen_widgets)?;
            }
            for ch in children {
                validate_node(ch, mat_ids, seen_nodes, seen_widgets, depth + 1)?;
            }
        }
        CompilerLayoutNode::Split {
            id,
            direction,
            sizes,
            children,
        } => {
            if id.trim().is_empty() || !seen_nodes.insert(id.clone()) {
                return Err(format!("Duplicate or empty split node id '{id}'."));
            }
            if direction != "horizontal" && direction != "vertical" {
                return Err(format!("Split '{id}' has invalid direction '{direction}'."));
            }
            if !sizes.is_empty() && sizes.len() != children.len() {
                return Err(format!(
                    "Split '{id}' sizes count ({}) != children count ({}).",
                    sizes.len(),
                    children.len()
                ));
            }
            if sizes.iter().any(|s| !s.is_finite() || *s <= 0.0) {
                return Err(format!(
                    "Split '{id}' sizes must be finite positive numbers."
                ));
            }
            for ch in children {
                validate_node(ch, mat_ids, seen_nodes, seen_widgets, depth + 1)?;
            }
        }
        CompilerLayoutNode::Tabs {
            id,
            tabs,
            surface_material_id,
            ..
        } => {
            if id.trim().is_empty() || !seen_nodes.insert(id.clone()) {
                return Err(format!("Duplicate or empty tabs node id '{id}'."));
            }
            if let Some(mat) = surface_material_id
                && !mat_ids.is_empty()
                && !mat_ids.contains(mat.as_str())
            {
                return Err(format!(
                    "Tabs '{id}' references unknown surfaceMaterialId '{mat}'."
                ));
            }
            if tabs.is_empty() {
                return Err(format!("Tabs '{id}' must contain at least one tab."));
            }
            for t in tabs {
                validate_node(&t.node, mat_ids, seen_nodes, seen_widgets, depth + 1)?;
            }
        }
        CompilerLayoutNode::Grid {
            id,
            columns,
            gap_px,
            children,
            ..
        } => {
            if id.trim().is_empty() || !seen_nodes.insert(id.clone()) {
                return Err(format!("Duplicate or empty grid node id '{id}'."));
            }
            if *columns == 0 {
                return Err(format!("Grid '{id}' columns must be >= 1."));
            }
            if !gap_px.is_finite() || *gap_px < 0.0 {
                return Err(format!("Grid '{id}' gapPx must be non-negative finite."));
            }
            for ch in children {
                validate_node(ch, mat_ids, seen_nodes, seen_widgets, depth + 1)?;
            }
        }
        CompilerLayoutNode::Viewport {
            id,
            surface_material_id,
            widget,
        } => {
            if id.trim().is_empty() || !seen_nodes.insert(id.clone()) {
                return Err(format!("Duplicate or empty viewport node id '{id}'."));
            }
            if let Some(mat) = surface_material_id
                && !mat_ids.is_empty()
                && !mat_ids.contains(mat.as_str())
            {
                return Err(format!(
                    "Viewport '{id}' references unknown surfaceMaterialId '{mat}'."
                ));
            }
            validate_widget(widget, seen_widgets)?;
        }
        CompilerLayoutNode::WidgetCluster {
            id,
            layout_direction,
            surface_material_id,
            widgets,
            ..
        } => {
            if id.trim().is_empty() || !seen_nodes.insert(id.clone()) {
                return Err(format!("Duplicate or empty widget-cluster node id '{id}'."));
            }
            if layout_direction != "row" && layout_direction != "column" {
                return Err(format!(
                    "WidgetCluster '{id}' has invalid layoutDirection '{layout_direction}'."
                ));
            }
            if let Some(mat) = surface_material_id
                && !mat_ids.is_empty()
                && !mat_ids.contains(mat.as_str())
            {
                return Err(format!(
                    "WidgetCluster '{id}' references unknown surfaceMaterialId '{mat}'."
                ));
            }
            for w in widgets {
                validate_widget(w, seen_widgets)?;
            }
        }
    }
    Ok(())
}

fn collect_node_widgets<'a>(node: &'a CompilerLayoutNode, out: &mut Vec<&'a WidgetControl>) {
    match node {
        CompilerLayoutNode::Panel {
            header_widgets,
            footer_widgets,
            children,
            ..
        } => {
            for w in header_widgets {
                out.push(w);
            }
            for ch in children {
                collect_node_widgets(ch, out);
            }
            for w in footer_widgets {
                out.push(w);
            }
        }
        CompilerLayoutNode::Split { children, .. } | CompilerLayoutNode::Grid { children, .. } => {
            for ch in children {
                collect_node_widgets(ch, out);
            }
        }
        CompilerLayoutNode::Tabs { tabs, .. } => {
            for t in tabs {
                collect_node_widgets(&t.node, out);
            }
        }
        CompilerLayoutNode::Viewport { widget, .. } => out.push(widget),
        CompilerLayoutNode::WidgetCluster { widgets, .. } => {
            for w in widgets {
                out.push(w);
            }
        }
    }
}

#[cfg(test)]
mod widget_control_tests {
    use super::WidgetControl;

    #[test]
    fn legacy_toggle_checkbox_style_round_trips_to_the_checkbox_contract() {
        let checkbox = WidgetControl::ToggleButton {
            id: "normalize".into(),
            label: "Normalize audio".into(),
            binding_key: "audio.normalize".into(),
            initial_value: true,
            active_color: None,
            style_variant: Some("checkbox".into()),
            glyph: None,
            width_px: None,
        };
        let encoded = serde_json::to_vec(&checkbox).unwrap();
        let decoded: WidgetControl = serde_json::from_slice(&encoded).unwrap();

        assert_eq!(decoded, checkbox);
        assert_eq!(
            decoded.canonical_widget_capability_id(),
            Some("ui.checkbox")
        );
        assert_eq!(decoded.id(), "normalize");
        assert_eq!(decoded.label(), "Normalize audio");
        assert_eq!(decoded.binding_key(), "audio.normalize");
        assert_eq!(
            decoded.canonical_widget_properties(),
            [
                ("label".into(), serde_json::json!("Normalize audio")),
                ("checked".into(), serde_json::json!(true)),
            ]
            .into_iter()
            .collect()
        );
    }

    #[test]
    fn asset_paths_reject_traversal_and_accept_relative_paths() {
        assert!(super::validate_relative_asset_path("test", "assets/horn.png").is_ok());
        assert!(super::validate_relative_asset_path("test", "../secret.png").is_err());
        assert!(super::validate_relative_asset_path("test", "/etc/passwd").is_err());
        assert!(super::validate_relative_asset_path("test", r"C:\temp\a.png").is_err());
        assert!(super::validate_relative_asset_path("test", "").is_err());
    }
}
