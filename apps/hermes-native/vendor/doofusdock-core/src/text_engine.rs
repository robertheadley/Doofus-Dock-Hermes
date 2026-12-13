//! Toolkit-independent Universal Text Engine IR and trait contracts.
//!
//! Defines canonical rich text documents, OpenType features, variable axes,
//! inline boxes, layout metrics, glyph/selection outputs, and a backend-agnostic
//! [`UniversalTextEngine`] trait so `doofusdock-core` never depends on Parley,
//! Cosmic Text, egui, or wgpu.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Current schema version for [`RichTextDocumentSpec`].
pub const TEXT_ENGINE_SCHEMA_VERSION: u32 = 1;

fn default_schema_version() -> u32 {
    TEXT_ENGINE_SCHEMA_VERSION
}

fn default_font_size_px() -> f32 {
    14.0
}

fn default_font_weight() -> f32 {
    400.0
}

fn default_line_height_multiplier() -> f32 {
    1.25
}

fn default_text_color() -> [u8; 4] {
    [232, 236, 242, 255]
}

fn default_font_family() -> String {
    "sans-serif".to_owned()
}

/// Paragraph horizontal alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextAlignment {
    #[default]
    Start,
    End,
    Left,
    Center,
    Right,
    Justify,
}

/// Text overflow strategy when constrained to a finite width.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextOverflow {
    #[default]
    Wrap,
    Clip,
    Ellipsis,
}

/// Writing/bidi base direction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextDirection {
    #[default]
    Auto,
    Ltr,
    Rtl,
}

/// Slant style of a font face.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextFontStyle {
    #[default]
    Normal,
    Italic,
    ObliqueDeg(f32),
}

/// Vertical alignment for embedded inline widget placeholders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TextVerticalAlign {
    #[default]
    Baseline,
    Top,
    Middle,
    Bottom,
}

/// 4-byte OpenType feature setting (e.g., `tnum = 1`, `smcp = 1`, `liga = 0`).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FontFeatureTag {
    pub tag: String,
    pub value: u32,
}

/// Continuous variable-font axis coordinate (e.g., `wght = 650.0`, `opsz = 14.0`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FontVariationAxis {
    pub tag: String,
    pub value: f32,
}

/// Drop shadow specification for styled text runs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextShadowSpec {
    pub offset_px: [f32; 2],
    #[serde(default)]
    pub blur_radius_px: f32,
    #[serde(default = "default_text_color")]
    pub color: [u8; 4],
}

/// Typographic styling applied globally or to an arbitrary byte-range span.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextStyleSpec {
    #[serde(default = "default_font_family")]
    pub font_family: String,
    #[serde(default = "default_font_size_px")]
    pub font_size_px: f32,
    #[serde(default = "default_font_weight")]
    pub font_weight: f32,
    #[serde(default)]
    pub font_style: TextFontStyle,
    #[serde(default = "default_line_height_multiplier")]
    pub line_height_multiplier: f32,
    #[serde(default)]
    pub letter_spacing_px: f32,
    #[serde(default)]
    pub word_spacing_px: f32,
    #[serde(default = "default_text_color")]
    pub color: [u8; 4],
    #[serde(default)]
    pub underline: bool,
    #[serde(default)]
    pub strikethrough: bool,
    #[serde(default)]
    pub features: Vec<FontFeatureTag>,
    #[serde(default)]
    pub variations: Vec<FontVariationAxis>,
    #[serde(default)]
    pub shadows: Vec<TextShadowSpec>,
}

impl Default for TextStyleSpec {
    fn default() -> Self {
        Self {
            font_family: default_font_family(),
            font_size_px: default_font_size_px(),
            font_weight: default_font_weight(),
            font_style: TextFontStyle::Normal,
            line_height_multiplier: default_line_height_multiplier(),
            letter_spacing_px: 0.0,
            word_spacing_px: 0.0,
            color: default_text_color(),
            underline: false,
            strikethrough: false,
            features: Vec::new(),
            variations: Vec::new(),
            shadows: Vec::new(),
        }
    }
}

impl TextStyleSpec {
    /// Validates typography invariants (positive finite sizes, valid 4-ASCII OpenType tags).
    pub fn validate(&self, context: &str) -> Result<(), String> {
        if self.font_family.trim().is_empty() {
            return Err(format!("{context}: font_family must not be empty"));
        }
        if !self.font_size_px.is_finite() || self.font_size_px <= 0.0 {
            return Err(format!(
                "{context}: font_size_px must be finite and > 0.0, got {}",
                self.font_size_px
            ));
        }
        if !self.font_weight.is_finite() || !(1.0..=1000.0).contains(&self.font_weight) {
            return Err(format!(
                "{context}: font_weight must be in 1.0..=1000.0, got {}",
                self.font_weight
            ));
        }
        if !self.line_height_multiplier.is_finite() || self.line_height_multiplier <= 0.0 {
            return Err(format!(
                "{context}: line_height_multiplier must be finite and > 0.0, got {}",
                self.line_height_multiplier
            ));
        }
        if !self.letter_spacing_px.is_finite() || !self.word_spacing_px.is_finite() {
            return Err(format!(
                "{context}: letter_spacing_px and word_spacing_px must be finite"
            ));
        }
        if let TextFontStyle::ObliqueDeg(deg) = self.font_style
            && (!deg.is_finite() || !(-90.0..=90.0).contains(&deg))
        {
            return Err(format!(
                "{context}: oblique angle must be in -90.0..=90.0 deg, got {deg}"
            ));
        }
        for feature in &self.features {
            if feature.tag.len() != 4 || !feature.tag.is_ascii() {
                return Err(format!(
                    "{context}: OpenType feature tag '{}' must be 4 ASCII chars",
                    feature.tag
                ));
            }
        }
        for axis in &self.variations {
            if axis.tag.len() != 4 || !axis.tag.is_ascii() || !axis.value.is_finite() {
                return Err(format!(
                    "{context}: variation axis '{}' must have a 4-char ASCII tag and finite value",
                    axis.tag
                ));
            }
        }
        for shadow in &self.shadows {
            if !shadow.offset_px[0].is_finite()
                || !shadow.offset_px[1].is_finite()
                || !shadow.blur_radius_px.is_finite()
                || shadow.blur_radius_px < 0.0
            {
                return Err(format!(
                    "{context}: text shadow offsets and non-negative blur radius must be finite"
                ));
            }
        }
        Ok(())
    }
}

/// Styled byte-range overlay within a [`RichTextDocumentSpec`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextSpanSpec {
    #[serde(default)]
    pub id: Option<String>,
    pub range_bytes: [usize; 2],
    pub style: TextStyleSpec,
}

/// Inline widget/badge placeholder anchored at a UTF-8 byte boundary.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InlineBoxSpec {
    pub id: String,
    pub byte_index: usize,
    pub width_px: f32,
    pub height_px: f32,
    #[serde(default)]
    pub baseline_px: Option<f32>,
    #[serde(default)]
    pub vertical_align: TextVerticalAlign,
}

/// Canonical rich-text document with spans, OpenType settings, and inline widget boxes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RichTextDocumentSpec {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    pub id: String,
    pub text: String,
    #[serde(default)]
    pub direction: TextDirection,
    #[serde(default)]
    pub align: TextAlignment,
    #[serde(default)]
    pub overflow: TextOverflow,
    #[serde(default)]
    pub default_style: TextStyleSpec,
    #[serde(default)]
    pub spans: Vec<TextSpanSpec>,
    #[serde(default)]
    pub inline_boxes: Vec<InlineBoxSpec>,
}

impl RichTextDocumentSpec {
    /// Creates a plain document with default styling.
    pub fn plain(id: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            schema_version: TEXT_ENGINE_SCHEMA_VERSION,
            id: id.into(),
            text: text.into(),
            direction: TextDirection::Auto,
            align: TextAlignment::Start,
            overflow: TextOverflow::Wrap,
            default_style: TextStyleSpec::default(),
            spans: Vec::new(),
            inline_boxes: Vec::new(),
        }
    }

    /// Validates byte boundaries, unique inline-box ids, and typographic properties.
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != TEXT_ENGINE_SCHEMA_VERSION {
            return Err(format!(
                "RichTextDocumentSpec '{}' has unsupported schema_version {} (expected {})",
                self.id, self.schema_version, TEXT_ENGINE_SCHEMA_VERSION
            ));
        }
        if self.id.trim().is_empty() {
            return Err("RichTextDocumentSpec id must not be empty".to_owned());
        }
        let doc_ctx = format!("RichTextDocumentSpec '{}'", self.id);
        self.default_style.validate(&doc_ctx)?;

        let len = self.text.len();
        for (idx, span) in self.spans.iter().enumerate() {
            let [start, end] = span.range_bytes;
            if start > end || end > len {
                return Err(format!(
                    "{doc_ctx}: span[{idx}] range {start}..{end} exceeds text length {len}"
                ));
            }
            if !self.text.is_char_boundary(start) || !self.text.is_char_boundary(end) {
                return Err(format!(
                    "{doc_ctx}: span[{idx}] range {start}..{end} does not fall on UTF-8 char boundaries"
                ));
            }
            span.style.validate(&format!("{doc_ctx}.spans[{idx}]"))?;
        }

        let mut seen_box_ids = BTreeSet::new();
        for (idx, inline_box) in self.inline_boxes.iter().enumerate() {
            if inline_box.id.trim().is_empty() {
                return Err(format!(
                    "{doc_ctx}: inline_boxes[{idx}] id must not be empty"
                ));
            }
            if !seen_box_ids.insert(inline_box.id.as_str()) {
                return Err(format!(
                    "{doc_ctx}: duplicate inline box id '{}'",
                    inline_box.id
                ));
            }
            if inline_box.byte_index > len || !self.text.is_char_boundary(inline_box.byte_index) {
                return Err(format!(
                    "{doc_ctx}: inline_boxes[{idx}] byte_index {} is not a valid char boundary",
                    inline_box.byte_index
                ));
            }
            if !inline_box.width_px.is_finite()
                || inline_box.width_px < 0.0
                || !inline_box.height_px.is_finite()
                || inline_box.height_px < 0.0
            {
                return Err(format!(
                    "{doc_ctx}: inline_boxes[{idx}] dimensions must be finite and non-negative"
                ));
            }
        }
        Ok(())
    }
}

/// Intrinsic and constrained layout metrics returned by [`UniversalTextEngine::measure_text`].
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct MeasuredTextMetrics {
    pub min_content_width_px: f32,
    pub max_content_width_px: f32,
    pub width_px: f32,
    pub height_px: f32,
    pub line_count: usize,
    pub first_baseline_px: f32,
    pub last_baseline_px: f32,
}

/// Per-line layout summary in logical pixel coordinates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextLineMetrics {
    pub line_index: usize,
    pub byte_range: [usize; 2],
    pub min_x_px: f32,
    pub max_x_px: f32,
    pub y_top_px: f32,
    pub line_height_px: f32,
    pub baseline_px: f32,
}

/// Shaped and positioned glyph ready for renderer-agnostic rasterization or vector submission.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PositionedGlyph {
    pub glyph_id: u32,
    pub font_id: u64,
    pub font_index: u32,
    pub font_size_px: f32,
    pub x_px: f32,
    pub y_px: f32,
    pub advance_px: f32,
    pub byte_range: [usize; 2],
    pub color: [u8; 4],
}

/// Resolved placement of an [`InlineBoxSpec`] within a shaped paragraph.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PositionedInlineBox {
    pub id: String,
    pub x_px: f32,
    pub y_px: f32,
    pub width_px: f32,
    pub height_px: f32,
    pub baseline_px: f32,
}

/// Full positioned layout output from [`UniversalTextEngine::layout_text`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextLayoutSnapshot {
    pub document_id: String,
    pub max_width_px: Option<f32>,
    pub metrics: MeasuredTextMetrics,
    pub is_rtl: bool,
    pub lines: Vec<TextLineMetrics>,
    pub glyphs: Vec<PositionedGlyph>,
    pub inline_boxes: Vec<PositionedInlineBox>,
}

/// Highlight rectangle covering part of a text selection.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct TextSelectionRect {
    pub line_index: usize,
    pub x_px: f32,
    pub y_px: f32,
    pub width_px: f32,
    pub height_px: f32,
}

/// Pointer hit-test result mapping local coordinates back to a UTF-8 byte boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextHitResult {
    pub byte_index: usize,
    pub is_trailing: bool,
    pub line_index: usize,
}

/// Toolkit-independent rich text shaping, measurement, and hit-testing backend contract.
pub trait UniversalTextEngine {
    /// Human-readable backend identifier (e.g., `"parley"`).
    fn backend_name(&self) -> &'static str;

    /// Registers an in-memory TTF/OTF/TTC font blob for deterministic shaping and fallback.
    fn register_font_bytes(&mut self, bytes: Vec<u8>) -> Result<(), String>;

    /// Measures intrinsic min/max widths and height under an optional wrapping width.
    fn measure_text(
        &mut self,
        doc: &RichTextDocumentSpec,
        max_width_px: Option<f32>,
    ) -> Result<MeasuredTextMetrics, String>;

    /// Computes positioned glyphs, lines, and inline widget boxes for `doc`.
    fn layout_text(
        &mut self,
        doc: &RichTextDocumentSpec,
        max_width_px: Option<f32>,
    ) -> Result<TextLayoutSnapshot, String>;

    /// Computes selection highlight rectangles across `[start_byte, end_byte)`.
    fn selection_rects(
        &mut self,
        doc: &RichTextDocumentSpec,
        max_width_px: Option<f32>,
        start_byte: usize,
        end_byte: usize,
    ) -> Result<Vec<TextSelectionRect>, String>;

    /// Maps a point relative to the layout top-left origin back to a UTF-8 byte boundary.
    fn hit_test(
        &mut self,
        doc: &RichTextDocumentSpec,
        max_width_px: Option<f32>,
        x_px: f32,
        y_px: f32,
    ) -> Result<TextHitResult, String>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_rich_text_document_boundaries_and_opentype_tags() {
        let valid = RichTextDocumentSpec {
            schema_version: TEXT_ENGINE_SCHEMA_VERSION,
            id: "readout-bpm".into(),
            text: "112 BPM · Metric Accent".into(),
            direction: TextDirection::Ltr,
            align: TextAlignment::Start,
            overflow: TextOverflow::Wrap,
            default_style: TextStyleSpec {
                font_family: "Inter, sans-serif".into(),
                font_size_px: 13.0,
                font_weight: 600.0,
                features: vec![FontFeatureTag {
                    tag: "tnum".into(),
                    value: 1,
                }],
                variations: vec![FontVariationAxis {
                    tag: "wght".into(),
                    value: 600.0,
                }],
                ..Default::default()
            },
            spans: vec![TextSpanSpec {
                id: Some("bpm-num".into()),
                range_bytes: [0, 3],
                style: TextStyleSpec {
                    color: [248, 210, 122, 255],
                    ..Default::default()
                },
            }],
            inline_boxes: vec![InlineBoxSpec {
                id: "pill-badge".into(),
                byte_index: 8,
                width_px: 28.0,
                height_px: 16.0,
                baseline_px: Some(12.0),
                vertical_align: TextVerticalAlign::Middle,
            }],
        };
        assert!(valid.validate().is_ok());

        let mut mid_utf8 = valid.clone();
        mid_utf8.spans[0].range_bytes = [0, 9]; // splits '·' UTF-8 sequence (bytes 8..10)
        assert!(mid_utf8.validate().is_err());

        let mut bad_tag = valid.clone();
        bad_tag.default_style.features[0].tag = "tnum_extra".into();
        assert!(bad_tag.validate().is_err());
    }

    #[test]
    fn round_trips_rich_text_document_spec_json() {
        let mut doc = RichTextDocumentSpec::plain("header-title", "CUIVRÉ Brass");
        doc.align = TextAlignment::Center;
        doc.default_style.letter_spacing_px = 1.6;
        let json = serde_json::to_string(&doc).expect("serialize");
        let parsed: RichTextDocumentSpec = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(doc, parsed);
    }
}
