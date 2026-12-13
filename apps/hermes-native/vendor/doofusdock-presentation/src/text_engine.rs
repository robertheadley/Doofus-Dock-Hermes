//! Toolkit-independent Parley text shaping backend and Taffy+Parley layout bridge.
//!
//! Implements [`doofusdock_core::UniversalTextEngine`] on top of Parley (Fontique +
//! HarfRust + Skrifa) with UTF-8 byte-offset preservation across `U+FFFC` inline widget
//! placeholders, OpenType feature/variation axis forwarding, bounded layout caching,
//! selection geometry, hit-testing, and direct integration with [`crate::box_layout`].

use crate::box_layout::{ComputedBoxLayout, solve_box_layout_with_measure};
use doofusdock_core::{
    BoxLayoutSpec, InlineBoxSpec, MeasuredTextMetrics, PositionedGlyph, PositionedInlineBox,
    RichTextDocumentSpec, TextAlignment, TextDirection, TextFontStyle, TextHitResult,
    TextLayoutSnapshot, TextLineMetrics, TextSelectionRect, TextStyleSpec, TextVerticalAlign,
    UniversalTextEngine,
};
use parley::setting::Tag;
use parley::{
    Affinity, Alignment, AlignmentOptions, Cursor, FontContext, FontFamily, FontFeature,
    FontFeatures, FontStyle, FontVariation, FontVariations, FontWeight, InlineBox, Layout,
    LayoutContext, LineHeight, PositionedLayoutItem, Selection, StyleProperty, VerticalAlign,
};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, VecDeque};

const MAX_TEXT_CACHE_ENTRIES: usize = 512;

/// Canonical cache lookup key for shaped text layouts.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct TextCacheKey {
    font_generation: u64,
    max_width_bits: Option<u32>,
    doc_json: String,
}

impl TextCacheKey {
    fn from_doc(
        font_generation: u64,
        doc: &RichTextDocumentSpec,
        max_width_px: Option<f32>,
    ) -> Result<Self, String> {
        let doc_json = serde_json::to_string(doc)
            .map_err(|e| format!("Failed to serialize RichTextDocumentSpec cache key: {e}"))?;
        let max_width_bits = max_width_px.map(f32::to_bits);
        Ok(Self {
            font_generation,
            max_width_bits,
            doc_json,
        })
    }
}

/// Maps UTF-8 byte offsets between canonical [`RichTextDocumentSpec::text`] and the
/// `U+FFFC`-augmented buffer passed to Parley.
struct EffectiveTextMap {
    text: String,
    inline_entries: Vec<(usize, usize, InlineBoxSpec)>,
    orig_to_eff_before: Vec<usize>,
    orig_to_eff_after: Vec<usize>,
    eff_to_orig: Vec<usize>,
}

impl EffectiveTextMap {
    fn build(doc: &RichTextDocumentSpec) -> Self {
        let orig = &doc.text;
        let orig_len = orig.len();

        let mut sorted_boxes: Vec<(usize, InlineBoxSpec)> = doc
            .inline_boxes
            .iter()
            .enumerate()
            .map(|(orig_idx, b)| (orig_idx, b.clone()))
            .collect();
        sorted_boxes.sort_by_key(|(orig_idx, b)| (b.byte_index, *orig_idx));

        let mut text = String::with_capacity(orig_len + sorted_boxes.len() * 3);
        let mut inline_entries = Vec::with_capacity(sorted_boxes.len());
        let mut orig_to_eff_before = vec![0usize; orig_len + 1];
        let mut orig_to_eff_after = vec![0usize; orig_len + 1];
        let mut eff_to_orig = Vec::with_capacity(orig_len + sorted_boxes.len() * 3 + 1);

        let mut box_cursor = 0usize;
        for (orig_pos, ch) in orig.char_indices() {
            orig_to_eff_before[orig_pos] = text.len();
            while box_cursor < sorted_boxes.len()
                && sorted_boxes[box_cursor].1.byte_index == orig_pos
            {
                let (orig_idx, ref spec) = sorted_boxes[box_cursor];
                let eff_idx = text.len();
                text.push('\u{FFFC}');
                for _ in 0..3 {
                    eff_to_orig.push(orig_pos);
                }
                inline_entries.push((orig_idx, eff_idx, spec.clone()));
                box_cursor += 1;
            }
            orig_to_eff_after[orig_pos] = text.len();
            let ch_start = text.len();
            text.push(ch);
            let ch_len = text.len() - ch_start;
            for offset in 0..ch_len {
                eff_to_orig.push(orig_pos + offset);
            }
        }

        // Handle inline boxes anchored at the end of `doc.text`.
        orig_to_eff_before[orig_len] = text.len();
        while box_cursor < sorted_boxes.len() && sorted_boxes[box_cursor].1.byte_index == orig_len {
            let (orig_idx, ref spec) = sorted_boxes[box_cursor];
            let eff_idx = text.len();
            text.push('\u{FFFC}');
            for _ in 0..3 {
                eff_to_orig.push(orig_len);
            }
            inline_entries.push((orig_idx, eff_idx, spec.clone()));
            box_cursor += 1;
        }
        orig_to_eff_after[orig_len] = text.len();
        eff_to_orig.push(orig_len);

        Self {
            text,
            inline_entries,
            orig_to_eff_before,
            orig_to_eff_after,
            eff_to_orig,
        }
    }

    fn map_orig_span(&self, [start, end]: [usize; 2]) -> std::ops::Range<usize> {
        let eff_start = self.orig_to_eff_after[start];
        let eff_end = if start == end {
            eff_start
        } else {
            self.orig_to_eff_before[end].max(eff_start)
        };
        eff_start..eff_end
    }

    fn map_orig_cursor(&self, orig_byte: usize) -> usize {
        self.orig_to_eff_after[orig_byte.min(self.orig_to_eff_after.len().saturating_sub(1))]
    }

    fn map_eff_to_orig(&self, eff_byte: usize) -> usize {
        self.eff_to_orig[eff_byte.min(self.eff_to_orig.len().saturating_sub(1))]
    }
}

/// Parley-backed [`UniversalTextEngine`] (Fontique + HarfRust + Skrifa).
pub struct ParleyTextEngine {
    font_cx: FontContext,
    layout_cx: LayoutContext<[u8; 4]>,
    font_generation: u64,
    snapshot_cache: HashMap<TextCacheKey, TextLayoutSnapshot>,
    cache_order: VecDeque<TextCacheKey>,
}

impl Default for ParleyTextEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl ParleyTextEngine {
    /// Creates a new Parley text engine pre-populated with discovered system fonts.
    pub fn new() -> Self {
        Self {
            font_cx: FontContext::new(),
            layout_cx: LayoutContext::new(),
            font_generation: 0,
            snapshot_cache: HashMap::new(),
            cache_order: VecDeque::new(),
        }
    }

    /// Number of currently cached layout snapshots.
    pub fn cached_layout_count(&self) -> usize {
        self.snapshot_cache.len()
    }

    /// Clears cached layout snapshots without unloading registered fonts.
    pub fn clear_cache(&mut self) {
        self.snapshot_cache.clear();
        self.cache_order.clear();
    }

    fn insert_cache(&mut self, key: TextCacheKey, snapshot: TextLayoutSnapshot) {
        if let std::collections::hash_map::Entry::Occupied(mut entry) =
            self.snapshot_cache.entry(key.clone())
        {
            entry.insert(snapshot);
            return;
        }
        if self.snapshot_cache.len() >= MAX_TEXT_CACHE_ENTRIES {
            while let Some(oldest) = self.cache_order.pop_front() {
                if self.snapshot_cache.remove(&oldest).is_some() {
                    break;
                }
            }
        }
        self.cache_order.push_back(key.clone());
        self.snapshot_cache.insert(key, snapshot);
    }

    fn push_style_default(builder: &mut parley::RangedBuilder<'_, [u8; 4]>, style: &TextStyleSpec) {
        for prop in build_style_properties(style) {
            builder.push_default(prop);
        }
    }

    fn push_style_span(
        builder: &mut parley::RangedBuilder<'_, [u8; 4]>,
        style: &TextStyleSpec,
        range: std::ops::Range<usize>,
    ) {
        if range.is_empty() {
            return;
        }
        for prop in build_style_properties(style) {
            builder.push(prop, range.clone());
        }
    }

    fn build_parley_layout(
        &mut self,
        doc: &RichTextDocumentSpec,
        max_width_px: Option<f32>,
    ) -> Result<(Layout<[u8; 4]>, EffectiveTextMap), String> {
        doc.validate()?;
        if let Some(w) = max_width_px
            && (!w.is_finite() || w < 0.0)
        {
            return Err(format!(
                "max_width_px must be finite and non-negative, got {w}"
            ));
        }

        let effective = EffectiveTextMap::build(doc);
        let mut builder =
            self.layout_cx
                .ranged_builder(&mut self.font_cx, &effective.text, 1.0, true);
        Self::push_style_default(&mut builder, &doc.default_style);
        for span in &doc.spans {
            let eff_range = effective.map_orig_span(span.range_bytes);
            Self::push_style_span(&mut builder, &span.style, eff_range);
        }
        for &(orig_idx, eff_idx, ref box_spec) in &effective.inline_entries {
            builder.push_inline_box(InlineBox {
                id: orig_idx as u64,
                index: eff_idx,
                width: box_spec.width_px,
                height: box_spec.height_px,
                baseline: box_spec.baseline_px,
                vertical_align: to_parley_vertical_align(box_spec.vertical_align),
            });
        }

        let mut layout = builder.build(&effective.text);
        layout.set_alignment(
            to_parley_alignment(doc.align, doc.direction),
            AlignmentOptions::default(),
        );
        layout.break_all_lines(max_width_px);
        Ok((layout, effective))
    }

    fn snapshot_from_layout(
        doc: &RichTextDocumentSpec,
        max_width_px: Option<f32>,
        layout: &Layout<[u8; 4]>,
        effective: &EffectiveTextMap,
    ) -> TextLayoutSnapshot {
        let cw = layout.calculate_content_widths();
        let line_count = layout.len();
        let mut lines = Vec::with_capacity(line_count);
        let mut glyphs = Vec::new();
        let mut inline_boxes = Vec::with_capacity(doc.inline_boxes.len());

        for (line_idx, line) in layout.lines().enumerate() {
            let lm = line.metrics();
            let tr = line.text_range();
            lines.push(TextLineMetrics {
                line_index: line_idx,
                byte_range: [
                    effective.map_eff_to_orig(tr.start),
                    effective.map_eff_to_orig(tr.end),
                ],
                min_x_px: lm.inline_min_coord,
                max_x_px: lm.inline_max_coord,
                y_top_px: lm.block_min_coord,
                line_height_px: lm.line_height,
                baseline_px: lm.baseline,
            });

            for item in line.items() {
                match item {
                    PositionedLayoutItem::GlyphRun(gr) => {
                        let run = gr.run();
                        let font = run.font();
                        let font_id = font.data.id();
                        let font_index = font.index;
                        let font_size_px = run.font_size();
                        let color = gr.style().brush;
                        let r_range = run.text_range();
                        let orig_range = [
                            effective.map_eff_to_orig(r_range.start),
                            effective.map_eff_to_orig(r_range.end),
                        ];
                        for g in gr.positioned_glyphs() {
                            glyphs.push(PositionedGlyph {
                                glyph_id: g.id,
                                font_id,
                                font_index,
                                font_size_px,
                                x_px: g.x,
                                y_px: g.y,
                                advance_px: g.advance,
                                byte_range: orig_range,
                                color,
                            });
                        }
                    }
                    PositionedLayoutItem::InlineBox(ib) => {
                        let id = doc
                            .inline_boxes
                            .get(ib.id as usize)
                            .map(|b| b.id.clone())
                            .unwrap_or_else(|| format!("inline_box_{}", ib.id));
                        inline_boxes.push(PositionedInlineBox {
                            id,
                            x_px: ib.x,
                            y_px: ib.y,
                            width_px: ib.width,
                            height_px: ib.height,
                            baseline_px: ib.baseline.unwrap_or(ib.height),
                        });
                    }
                }
            }
        }

        let metrics = MeasuredTextMetrics {
            min_content_width_px: cw.min,
            max_content_width_px: cw.max,
            width_px: layout.width(),
            height_px: layout.height(),
            line_count,
            first_baseline_px: layout.first_baseline().unwrap_or(0.0),
            last_baseline_px: layout.last_baseline().unwrap_or(0.0),
        };

        TextLayoutSnapshot {
            document_id: doc.id.clone(),
            max_width_px,
            metrics,
            is_rtl: layout.is_rtl(),
            lines,
            glyphs,
            inline_boxes,
        }
    }
}

impl UniversalTextEngine for ParleyTextEngine {
    fn backend_name(&self) -> &'static str {
        "parley"
    }

    fn register_font_bytes(&mut self, bytes: Vec<u8>) -> Result<(), String> {
        if bytes.is_empty() {
            return Err("Font bytes buffer must not be empty".to_owned());
        }
        let registered = self.font_cx.collection.register_fonts(bytes.into(), None);
        if registered.is_empty() {
            return Err("No valid font faces decoded from supplied font bytes".to_owned());
        }
        self.font_generation = self.font_generation.saturating_add(1);
        self.clear_cache();
        Ok(())
    }

    fn measure_text(
        &mut self,
        doc: &RichTextDocumentSpec,
        max_width_px: Option<f32>,
    ) -> Result<MeasuredTextMetrics, String> {
        Ok(self.layout_text(doc, max_width_px)?.metrics)
    }

    fn layout_text(
        &mut self,
        doc: &RichTextDocumentSpec,
        max_width_px: Option<f32>,
    ) -> Result<TextLayoutSnapshot, String> {
        doc.validate()?;
        let cache_key = TextCacheKey::from_doc(self.font_generation, doc, max_width_px)?;
        if let Some(cached) = self.snapshot_cache.get(&cache_key) {
            return Ok(cached.clone());
        }

        let (layout, effective) = self.build_parley_layout(doc, max_width_px)?;
        let snapshot = Self::snapshot_from_layout(doc, max_width_px, &layout, &effective);
        self.insert_cache(cache_key, snapshot.clone());
        Ok(snapshot)
    }

    fn selection_rects(
        &mut self,
        doc: &RichTextDocumentSpec,
        max_width_px: Option<f32>,
        start_byte: usize,
        end_byte: usize,
    ) -> Result<Vec<TextSelectionRect>, String> {
        let len = doc.text.len();
        if start_byte > end_byte || end_byte > len {
            return Err(format!(
                "Selection range {start_byte}..{end_byte} exceeds document byte length {len}"
            ));
        }
        if !doc.text.is_char_boundary(start_byte) || !doc.text.is_char_boundary(end_byte) {
            return Err(format!(
                "Selection range {start_byte}..{end_byte} must align to UTF-8 char boundaries"
            ));
        }
        let (layout, effective) = self.build_parley_layout(doc, max_width_px)?;
        let eff_start = effective.map_orig_cursor(start_byte);
        let eff_end = effective.map_orig_cursor(end_byte);
        let selection = Selection::new(
            Cursor::from_byte_index(&layout, eff_start, Affinity::Downstream),
            Cursor::from_byte_index(&layout, eff_end, Affinity::Upstream),
        );
        Ok(selection
            .geometry(&layout)
            .into_iter()
            .map(|(bbox, line_index)| TextSelectionRect {
                line_index,
                x_px: bbox.x0 as f32,
                y_px: bbox.y0 as f32,
                width_px: bbox.width().max(0.0) as f32,
                height_px: bbox.height().max(0.0) as f32,
            })
            .collect())
    }

    fn hit_test(
        &mut self,
        doc: &RichTextDocumentSpec,
        max_width_px: Option<f32>,
        x_px: f32,
        y_px: f32,
    ) -> Result<TextHitResult, String> {
        if !x_px.is_finite() || !y_px.is_finite() {
            return Err("hit_test coordinates must be finite".to_owned());
        }
        let (layout, effective) = self.build_parley_layout(doc, max_width_px)?;
        let cursor = Cursor::from_point(&layout, x_px, y_px);
        let eff_idx = cursor.index();
        let line_index = layout
            .lines()
            .position(|line| {
                let r = line.text_range();
                eff_idx >= r.start && eff_idx <= r.end
            })
            .unwrap_or_else(|| layout.len().saturating_sub(1));

        Ok(TextHitResult {
            byte_index: effective.map_eff_to_orig(eff_idx),
            is_trailing: cursor.affinity() == Affinity::Upstream,
            line_index,
        })
    }
}

/// Solves a CSS Flexbox/Grid [`BoxLayoutSpec`] using real [`UniversalTextEngine`]
/// measurements for every leaf node referencing `text_block_id`.
pub fn solve_box_layout_with_text(
    spec: &BoxLayoutSpec,
    viewport_px: [f32; 2],
    documents: &BTreeMap<String, RichTextDocumentSpec>,
    text_engine: &mut dyn UniversalTextEngine,
) -> Result<ComputedBoxLayout, String> {
    let mut missing_or_invalid: Option<String> = None;
    let solution =
        solve_box_layout_with_measure(spec, viewport_px, |text_id, known_w, _known_h| {
            if let Some(doc) = documents.get(text_id) {
                match text_engine.measure_text(doc, known_w) {
                    Ok(metrics) => {
                        let measured_w = match known_w {
                            Some(limit) if limit > 0.0 => metrics
                                .width_px
                                .min(limit)
                                .max(metrics.min_content_width_px.min(limit)),
                            Some(_) => metrics.min_content_width_px,
                            None => metrics.max_content_width_px,
                        };
                        [measured_w.ceil(), metrics.height_px.ceil()]
                    }
                    Err(err) => {
                        if missing_or_invalid.is_none() {
                            missing_or_invalid = Some(err);
                        }
                        [0.0, 0.0]
                    }
                }
            } else {
                if missing_or_invalid.is_none() {
                    missing_or_invalid = Some(format!(
                        "BoxLayout references missing RichTextDocumentSpec '{text_id}'"
                    ));
                }
                [0.0, 0.0]
            }
        })?;
    if let Some(err) = missing_or_invalid {
        return Err(err);
    }
    Ok(solution)
}

fn to_parley_alignment(align: TextAlignment, direction: TextDirection) -> Alignment {
    match (align, direction) {
        (TextAlignment::Start, TextDirection::Rtl) => Alignment::End,
        (TextAlignment::Start, _) => Alignment::Start,
        (TextAlignment::End, TextDirection::Rtl) => Alignment::Start,
        (TextAlignment::End, _) => Alignment::End,
        (TextAlignment::Left, _) => Alignment::Left,
        (TextAlignment::Center, _) => Alignment::Center,
        (TextAlignment::Right, _) => Alignment::Right,
        (TextAlignment::Justify, _) => Alignment::Justify,
    }
}

fn to_parley_vertical_align(align: TextVerticalAlign) -> VerticalAlign {
    match align {
        TextVerticalAlign::Baseline => VerticalAlign::BASELINE,
        TextVerticalAlign::Top => VerticalAlign::TOP,
        TextVerticalAlign::Middle => VerticalAlign::MIDDLE,
        TextVerticalAlign::Bottom => VerticalAlign::BOTTOM,
    }
}

fn parse_tag(tag_str: &str) -> Option<Tag> {
    let bytes = tag_str.as_bytes();
    if bytes.len() == 4 && tag_str.is_ascii() {
        Some(Tag::from_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    } else {
        None
    }
}

fn build_style_properties<'a>(style: &'a TextStyleSpec) -> Vec<StyleProperty<'a, [u8; 4]>> {
    let mut props = Vec::with_capacity(12);
    props.push(StyleProperty::FontFamily(FontFamily::from(
        style.font_family.as_str(),
    )));
    props.push(StyleProperty::FontSize(style.font_size_px));
    props.push(StyleProperty::FontWeight(FontWeight::new(
        style.font_weight,
    )));
    props.push(StyleProperty::FontStyle(match style.font_style {
        TextFontStyle::Normal => FontStyle::Normal,
        TextFontStyle::Italic => FontStyle::Italic,
        TextFontStyle::ObliqueDeg(deg) => FontStyle::Oblique(Some(deg)),
    }));
    props.push(StyleProperty::LineHeight(LineHeight::FontSizeRelative(
        style.line_height_multiplier,
    )));
    props.push(StyleProperty::LetterSpacing(style.letter_spacing_px));
    props.push(StyleProperty::WordSpacing(style.word_spacing_px));
    props.push(StyleProperty::Brush(style.color));
    props.push(StyleProperty::Underline(style.underline));
    props.push(StyleProperty::Strikethrough(style.strikethrough));

    if !style.features.is_empty() {
        let features: Vec<FontFeature> = style
            .features
            .iter()
            .filter_map(|f| {
                parse_tag(&f.tag)
                    .map(|tag| FontFeature::new(tag, f.value.min(u16::MAX as u32) as u16))
            })
            .collect();
        if !features.is_empty() {
            props.push(StyleProperty::FontFeatures(FontFeatures::List(Cow::Owned(
                features,
            ))));
        }
    }

    if !style.variations.is_empty() {
        let variations: Vec<FontVariation> = style
            .variations
            .iter()
            .filter_map(|v| parse_tag(&v.tag).map(|tag| FontVariation::new(tag, v.value)))
            .collect();
        if !variations.is_empty() {
            props.push(StyleProperty::FontVariations(FontVariations::List(
                Cow::Owned(variations),
            )));
        }
    }

    props
}

#[cfg(test)]
mod tests {
    use super::*;
    use doofusdock_core::{
        BOX_LAYOUT_SCHEMA_VERSION, BoxDisplay, BoxNodeSpec, BoxStyleSpec, FontFeatureTag,
        TEXT_ENGINE_SCHEMA_VERSION, TextSpanSpec,
    };

    fn sample_doc() -> RichTextDocumentSpec {
        RichTextDocumentSpec {
            schema_version: TEXT_ENGINE_SCHEMA_VERSION,
            id: "swing-caption".into(),
            text: "Swing Ratio 65% — Laid-Back Pocket Offset 40 ms with Smart-Voicing Brass".into(),
            direction: TextDirection::Ltr,
            align: TextAlignment::Left,
            overflow: doofusdock_core::TextOverflow::Wrap,
            default_style: TextStyleSpec {
                font_family: "Segoe UI, Arial, sans-serif".into(),
                font_size_px: 14.0,
                font_weight: 500.0,
                features: vec![FontFeatureTag {
                    tag: "tnum".into(),
                    value: 1,
                }],
                ..Default::default()
            },
            spans: vec![TextSpanSpec {
                id: Some("ratio-value".into()),
                range_bytes: [12, 15],
                style: TextStyleSpec {
                    font_family: "Segoe UI, Arial, sans-serif".into(),
                    font_size_px: 15.0,
                    font_weight: 700.0,
                    color: [248, 210, 122, 255],
                    ..Default::default()
                },
            }],
            inline_boxes: vec![],
        }
    }

    #[test]
    fn shapes_wraps_and_caches_rich_text_with_parley() {
        let mut engine = ParleyTextEngine::new();
        assert_eq!(engine.backend_name(), "parley");

        let doc = sample_doc();
        let wide = engine.layout_text(&doc, Some(900.0)).expect("wide layout");
        let narrow = engine
            .layout_text(&doc, Some(150.0))
            .expect("narrow layout");

        assert!(
            !wide.glyphs.is_empty(),
            "expected system fonts to shape non-empty glyphs on host"
        );
        assert!(wide.metrics.max_content_width_px > wide.metrics.min_content_width_px);
        assert_eq!(wide.metrics.line_count, 1);
        assert!(narrow.metrics.line_count > 1);
        assert!(narrow.metrics.height_px > wide.metrics.height_px);
        assert_eq!(engine.cached_layout_count(), 2);

        // Cache hit produces identical snapshot without growing cache.
        let narrow_cached = engine
            .layout_text(&doc, Some(150.0))
            .expect("cached layout");
        assert_eq!(narrow, narrow_cached);
        assert_eq!(engine.cached_layout_count(), 2);

        // Span brush color is preserved on shaped glyph runs.
        assert!(wide.glyphs.iter().any(|g| g.color == [248, 210, 122, 255]));
    }

    #[test]
    fn positions_inline_boxes_and_maps_selection_and_hit_testing() {
        let mut engine = ParleyTextEngine::new();
        let mut doc = sample_doc();
        doc.inline_boxes.push(InlineBoxSpec {
            id: "active-led".into(),
            byte_index: 12,
            width_px: 18.0,
            height_px: 14.0,
            baseline_px: Some(11.0),
            vertical_align: TextVerticalAlign::Middle,
        });

        let snapshot = engine
            .layout_text(&doc, Some(600.0))
            .expect("inline layout");
        assert_eq!(snapshot.inline_boxes.len(), 1);
        let placed = &snapshot.inline_boxes[0];
        assert_eq!(placed.id, "active-led");
        assert_eq!(placed.width_px, 18.0);
        assert!(placed.x_px > 10.0);

        let sel = engine
            .selection_rects(&doc, Some(600.0), 0, 11)
            .expect("selection geometry");
        assert!(!sel.is_empty());
        assert!(sel[0].width_px > 10.0);

        let hit = engine
            .hit_test(&doc, Some(600.0), 2.0, placed.y_px + 4.0)
            .expect("hit test");
        assert!(hit.byte_index <= 3);
        assert_eq!(hit.line_index, 0);
    }

    #[test]
    fn bridges_parley_measurements_into_taffy_box_layout() {
        let mut engine = ParleyTextEngine::new();
        let doc = sample_doc();
        let mut docs = BTreeMap::new();
        docs.insert("caption".into(), doc.clone());

        let layout_spec = BoxLayoutSpec {
            schema_version: BOX_LAYOUT_SCHEMA_VERSION,
            id: "parley-taffy-bridge".into(),
            root: BoxNodeSpec {
                id: "panel".into(),
                style: BoxStyleSpec {
                    display: BoxDisplay::Flex,
                    width: doofusdock_core::BoxDimension::Px(200.0),
                    padding: doofusdock_core::BoxEdges::px_all(12.0),
                    ..Default::default()
                },
                children: vec![BoxNodeSpec {
                    id: "caption_node".into(),
                    text_block_id: Some("caption".into()),
                    ..Default::default()
                }],
                ..Default::default()
            },
        };

        let computed = solve_box_layout_with_text(&layout_spec, [200.0, 400.0], &docs, &mut engine)
            .expect("taffy+parley layout");
        let caption_rect = &computed.rects["caption_node"];
        assert!(caption_rect.width <= 176.5);
        assert!(
            caption_rect.height > 20.0,
            "expected wrapped multi-line Parley height inside 176px content box, got {}",
            caption_rect.height
        );
    }
}
