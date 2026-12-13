//! Inverse Taffy layout inference from observed bounds with single-viewport
//! ambiguity tracking and Parley `UniversalTextEngine` text measurement (`VR-04`).
//!
//! Given observed pixel rectangles for a UI hierarchy, reconstructs a validated
//! canonical [`BoxLayoutSpec`] (Flex Row, Flex Column, CSS Grid, or positioned
//! fallback), annotates non-unique single-viewport hypotheses (`FixedVsFlexGrow`,
//! `FixedVsFractionalGridTrack`, `TextIntrinsicVsFixedBox`, etc.), and immediately
//! verifies the reconstruction through the forward Taffy solver.

use crate::box_layout::{ComputedBoxLayout, solve_box_layout_with_measure};
use doofusdock_core::{
    BOX_LAYOUT_SCHEMA_VERSION, BoxAlign, BoxDimension, BoxDisplay, BoxEdges, BoxLayoutSpec,
    BoxNodeSpec, BoxPosition, BoxStyleSpec, FlexDirection, GridPlacementSpec, GridTrackSpec,
    RichTextDocumentSpec, UniversalTextEngine,
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Hard bound on nodes accepted by inverse layout inference.
pub const MAX_INVERSE_LAYOUT_NODES: usize = 512;

/// Observed bounding-box input node extracted from an image or visual tree.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ObservedBoundsNode {
    pub id: String,
    /// Bounding rectangle `[x, y, width, height]` in root/viewport pixel coordinates.
    pub bounds_px: [f32; 4],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_block_id: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<ObservedBoundsNode>,
}

/// Tolerances and ambiguity reporting configuration for inverse layout inference.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct InverseLayoutConfig {
    pub axis_tolerance_px: f32,
    pub gap_tolerance_px: f32,
    pub padding_tolerance_px: f32,
    pub single_viewport: bool,
}

impl Default for InverseLayoutConfig {
    fn default() -> Self {
        Self {
            axis_tolerance_px: 2.5,
            gap_tolerance_px: 2.5,
            padding_tolerance_px: 2.5,
            single_viewport: true,
        }
    }
}

/// Reason a single observed frame admits multiple valid responsive CSS models.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LayoutAmbiguityKind {
    FixedVsFlexGrow,
    FixedVsFractionalGridTrack,
    CrossAxisStretchVsExplicitSize,
    AbsoluteOverlapFallback,
    TextIntrinsicVsFixedBox,
}

/// Recorded single-viewport ambiguity tied to a specific reconstructed `BoxNodeSpec`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LayoutAmbiguityNote {
    pub node_id: String,
    pub kind: LayoutAmbiguityKind,
    pub confidence: f32,
    pub explanation: String,
}

/// Per-node forward-verification error (`max(|solved - observed|)` over 4 edges).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NodeFitError {
    pub node_id: String,
    pub max_edge_error_px: f32,
}

/// Complete inferred [`BoxLayoutSpec`], verified forward Taffy solution, and residuals.
#[derive(Clone, Debug, PartialEq)]
pub struct InferredBoxLayoutReport {
    pub spec: BoxLayoutSpec,
    pub verified_solution: ComputedBoxLayout,
    pub max_position_error_px: f32,
    pub mean_position_error_px: f32,
    pub node_errors: Vec<NodeFitError>,
    pub ambiguities: Vec<LayoutAmbiguityNote>,
}

struct NoTextEngine;

impl UniversalTextEngine for NoTextEngine {
    fn backend_name(&self) -> &'static str {
        "none"
    }

    fn register_font_bytes(&mut self, _font_bytes: Vec<u8>) -> Result<(), String> {
        Err("No text engine configured".into())
    }

    fn measure_text(
        &mut self,
        _doc: &RichTextDocumentSpec,
        _max_width_px: Option<f32>,
    ) -> Result<doofusdock_core::MeasuredTextMetrics, String> {
        Err("No text engine configured".into())
    }

    fn layout_text(
        &mut self,
        _doc: &RichTextDocumentSpec,
        _max_width_px: Option<f32>,
    ) -> Result<doofusdock_core::TextLayoutSnapshot, String> {
        Err("No text engine configured".into())
    }

    fn hit_test(
        &mut self,
        _doc: &RichTextDocumentSpec,
        _max_width_px: Option<f32>,
        _x_px: f32,
        _y_px: f32,
    ) -> Result<doofusdock_core::TextHitResult, String> {
        Err("No text engine configured".into())
    }

    fn selection_rects(
        &mut self,
        _doc: &RichTextDocumentSpec,
        _max_width_px: Option<f32>,
        _anchor_byte: usize,
        _focus_byte: usize,
    ) -> Result<Vec<doofusdock_core::TextSelectionRect>, String> {
        Err("No text engine configured".into())
    }
}

fn validate_observed_tree(
    node: &ObservedBoundsNode,
    seen: &mut BTreeSet<String>,
    count: &mut usize,
) -> Result<(), String> {
    if node.id.trim().is_empty() || node.id.len() > 128 {
        return Err("ObservedBoundsNode id must be non-empty and at most 128 bytes.".into());
    }
    if !seen.insert(node.id.clone()) {
        return Err(format!("Duplicate ObservedBoundsNode id '{}'.", node.id));
    }
    *count += 1;
    if *count > MAX_INVERSE_LAYOUT_NODES {
        return Err(format!(
            "ObservedBoundsNode count exceeds MAX_INVERSE_LAYOUT_NODES ({MAX_INVERSE_LAYOUT_NODES})."
        ));
    }
    let [x, y, w, h] = node.bounds_px;
    if !x.is_finite() || !y.is_finite() || !w.is_finite() || !h.is_finite() || w < 0.0 || h < 0.0 {
        return Err(format!(
            "ObservedBoundsNode '{}' has invalid bounds {:?}.",
            node.id, node.bounds_px
        ));
    }
    for child in &node.children {
        validate_observed_tree(child, seen, count)?;
    }
    Ok(())
}

fn collect_observed_bounds(node: &ObservedBoundsNode, out: &mut BTreeMap<String, [f32; 4]>) {
    out.insert(node.id.clone(), node.bounds_px);
    for child in &node.children {
        collect_observed_bounds(child, out);
    }
}

fn any_siblings_overlap(children: &[&ObservedBoundsNode], tol: f32) -> bool {
    for i in 0..children.len() {
        let [ax, ay, aw, ah] = children[i].bounds_px;
        for b in &children[(i + 1)..] {
            let [bx, by, bw, bh] = b.bounds_px;
            let overlap_x = (ax + aw).min(bx + bw) - ax.max(bx);
            let overlap_y = (ay + ah).min(by + bh) - ay.max(by);
            if overlap_x > tol && overlap_y > tol {
                return true;
            }
        }
    }
    false
}

fn children_fit_inside_parent(parent: [f32; 4], children: &[ObservedBoundsNode], tol: f32) -> bool {
    let [px, py, pw, ph] = parent;
    children.iter().all(|c| {
        let [cx, cy, cw, ch] = c.bounds_px;
        cx >= px - tol && cy >= py - tol && cx + cw <= px + pw + tol && cy + ch <= py + ph + tol
    })
}

fn compute_padding_and_inner(
    parent: [f32; 4],
    children: &[ObservedBoundsNode],
) -> (BoxEdges, [f32; 4]) {
    let [px, py, pw, ph] = parent;
    let mut min_x = px + pw;
    let mut min_y = py + ph;
    let mut max_r = px;
    let mut max_b = py;
    for child in children {
        let [cx, cy, cw, ch] = child.bounds_px;
        min_x = min_x.min(cx);
        min_y = min_y.min(cy);
        max_r = max_r.max(cx + cw);
        max_b = max_b.max(cy + ch);
    }
    let left = (min_x - px).max(0.0);
    let top = (min_y - py).max(0.0);
    let right = ((px + pw) - max_r).max(0.0);
    let bottom = ((py + ph) - max_b).max(0.0);
    let edges = BoxEdges {
        top: BoxDimension::Px(top),
        right: BoxDimension::Px(right),
        bottom: BoxDimension::Px(bottom),
        left: BoxDimension::Px(left),
    };
    let inner = [
        px + left,
        py + top,
        (pw - left - right).max(0.0),
        (ph - top - bottom).max(0.0),
    ];
    (edges, inner)
}

fn infer_cross_axis_align(
    coords: &[(f32, f32)],
    inner_start: f32,
    inner_size: f32,
    tol: f32,
) -> (BoxAlign, bool) {
    let all_stretch = coords.iter().all(|&(start, size)| {
        (start - inner_start).abs() <= tol && (size - inner_size).abs() <= tol
    });
    if all_stretch {
        return (BoxAlign::Stretch, true);
    }
    let all_start = coords
        .iter()
        .all(|&(start, _)| (start - inner_start).abs() <= tol);
    if all_start {
        return (BoxAlign::Start, false);
    }
    let inner_center = inner_start + inner_size * 0.5;
    let all_center = coords
        .iter()
        .all(|&(start, size)| ((start + size * 0.5) - inner_center).abs() <= tol);
    if all_center {
        return (BoxAlign::Center, false);
    }
    let inner_end = inner_start + inner_size;
    let all_end = coords
        .iter()
        .all(|&(start, size)| ((start + size) - inner_end).abs() <= tol);
    if all_end {
        return (BoxAlign::End, false);
    }
    (BoxAlign::Start, false)
}

#[derive(Clone, Copy)]
struct Band {
    min: f32,
    max: f32,
}

fn cluster_1d_bands(intervals: &[(f32, f32)], tol: f32) -> Vec<Band> {
    let mut sorted = intervals.to_vec();
    sorted.sort_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.total_cmp(&b.1)));
    let mut bands: Vec<Band> = Vec::new();
    for (start, end) in sorted {
        if let Some(last) = bands.last_mut()
            && start + tol < last.max
        {
            last.min = last.min.min(start);
            last.max = last.max.max(end);
        } else {
            bands.push(Band {
                min: start,
                max: end,
            });
        }
    }
    bands
}

#[allow(clippy::too_many_arguments)]
fn infer_flex_children(
    sorted_children: &[&ObservedBoundsNode],
    child_nodes_by_id: &mut BTreeMap<String, BoxNodeSpec>,
    parent_style: &mut BoxStyleSpec,
    horizontal: bool,
    inner: [f32; 4],
    padding: BoxEdges,
    config: &InverseLayoutConfig,
    ambiguities: &mut Vec<LayoutAmbiguityNote>,
    parent_id: &str,
) {
    parent_style.display = BoxDisplay::Flex;
    parent_style.flex_direction = if horizontal {
        FlexDirection::Row
    } else {
        FlexDirection::Column
    };
    parent_style.padding = padding;

    let main_vals: Vec<(f32, f32)> = sorted_children
        .iter()
        .map(|c| {
            let [x, y, w, h] = c.bounds_px;
            if horizontal { (x, w) } else { (y, h) }
        })
        .collect();
    let cross_vals: Vec<(f32, f32)> = sorted_children
        .iter()
        .map(|c| {
            let [x, y, w, h] = c.bounds_px;
            if horizontal { (y, h) } else { (x, w) }
        })
        .collect();

    let (inner_main_start, inner_main_size, inner_cross_start, inner_cross_size) = if horizontal {
        (inner[0], inner[2], inner[1], inner[3])
    } else {
        (inner[1], inner[3], inner[0], inner[2])
    };

    let (align, is_stretch) = infer_cross_axis_align(
        &cross_vals,
        inner_cross_start,
        inner_cross_size,
        config.axis_tolerance_px,
    );
    parent_style.align_items = Some(align);

    let mut gaps = Vec::with_capacity(main_vals.len().saturating_sub(1));
    for i in 0..main_vals.len().saturating_sub(1) {
        let gap = (main_vals[i + 1].0 - (main_vals[i].0 + main_vals[i].1)).max(0.0);
        gaps.push(gap);
    }
    let min_gap = gaps.iter().copied().fold(f32::INFINITY, f32::min);
    let max_gap = gaps.iter().copied().fold(0.0_f32, f32::max);
    let base_gap = if gaps.is_empty() {
        0.0
    } else if (max_gap - min_gap) <= config.gap_tolerance_px {
        gaps.iter().sum::<f32>() / gaps.len() as f32
    } else {
        min_gap
    };
    parent_style.gap_px = if horizontal {
        [base_gap, 0.0]
    } else {
        [0.0, base_gap]
    };

    // Preserve any subtle leading offset or non-uniform gap residual via child margins.
    let mut cursor = inner_main_start;
    for (idx, child) in sorted_children.iter().enumerate() {
        let (main_pos, main_size) = main_vals[idx];
        let (cross_pos, _) = cross_vals[idx];
        let spec = child_nodes_by_id
            .get_mut(&child.id)
            .expect("child node inserted");
        let expected_main = if idx == 0 { cursor } else { cursor + base_gap };
        let main_margin = (main_pos - expected_main).max(0.0);
        let cross_margin = if align == BoxAlign::Start {
            (cross_pos - inner_cross_start).max(0.0)
        } else {
            0.0
        };
        if horizontal {
            spec.style.margin.left = BoxDimension::Px(main_margin);
            spec.style.margin.top = BoxDimension::Px(cross_margin);
        } else {
            spec.style.margin.top = BoxDimension::Px(main_margin);
            spec.style.margin.left = BoxDimension::Px(cross_margin);
        }
        cursor = expected_main + main_margin + main_size;
    }

    if config.single_viewport {
        let total_span = main_vals
            .last()
            .map(|(p, s)| (p + s) - inner_main_start)
            .unwrap_or(0.0);
        if (total_span - inner_main_size).abs() <= config.axis_tolerance_px
            && !sorted_children.is_empty()
        {
            ambiguities.push(LayoutAmbiguityNote {
                node_id: parent_id.to_owned(),
                kind: LayoutAmbiguityKind::FixedVsFlexGrow,
                confidence: 0.65,
                explanation: "Children fill single-viewport container extent; explicit px sizes may represent flex_grow weights.".into(),
            });
        }
        if is_stretch && !sorted_children.is_empty() {
            ambiguities.push(LayoutAmbiguityNote {
                node_id: parent_id.to_owned(),
                kind: LayoutAmbiguityKind::CrossAxisStretchVsExplicitSize,
                confidence: 0.72,
                explanation: "Children span full cross-axis extent; explicit px sizes match BoxAlign::Stretch.".into(),
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn try_infer_grid_children(
    node: &ObservedBoundsNode,
    child_nodes_by_id: &mut BTreeMap<String, BoxNodeSpec>,
    parent_style: &mut BoxStyleSpec,
    padding: BoxEdges,
    config: &InverseLayoutConfig,
    ambiguities: &mut Vec<LayoutAmbiguityNote>,
) -> bool {
    let x_intervals: Vec<(f32, f32)> = node
        .children
        .iter()
        .map(|c| (c.bounds_px[0], c.bounds_px[0] + c.bounds_px[2]))
        .collect();
    let y_intervals: Vec<(f32, f32)> = node
        .children
        .iter()
        .map(|c| (c.bounds_px[1], c.bounds_px[1] + c.bounds_px[3]))
        .collect();
    let col_bands = cluster_1d_bands(&x_intervals, config.axis_tolerance_px);
    let row_bands = cluster_1d_bands(&y_intervals, config.axis_tolerance_px);
    if col_bands.len() < 2 || row_bands.len() < 2 {
        return false;
    }

    let find_band = |bands: &[Band], start: f32, end: f32| -> Option<usize> {
        let mut hit = None;
        for (idx, band) in bands.iter().enumerate() {
            let ov = end.min(band.max) - start.max(band.min);
            if ov > 0.0 {
                if hit.is_some() {
                    return None;
                }
                hit = Some(idx);
            }
        }
        hit
    };

    let mut assignments = Vec::with_capacity(node.children.len());
    let mut occupied = BTreeSet::new();
    for child in &node.children {
        let [cx, cy, cw, ch] = child.bounds_px;
        let Some(c_idx) = find_band(&col_bands, cx, cx + cw) else {
            return false;
        };
        let Some(r_idx) = find_band(&row_bands, cy, cy + ch) else {
            return false;
        };
        if !occupied.insert((r_idx, c_idx)) {
            return false;
        }
        assignments.push((child, r_idx, c_idx));
    }

    let col_gaps: Vec<f32> = col_bands
        .windows(2)
        .map(|w| (w[1].min - w[0].max).max(0.0))
        .collect();
    let row_gaps: Vec<f32> = row_bands
        .windows(2)
        .map(|w| (w[1].min - w[0].max).max(0.0))
        .collect();

    let uniform_or_zero = |gaps: &[f32]| -> (f32, bool) {
        let Some(&first) = gaps.first() else {
            return (0.0, true);
        };
        let max_diff = gaps
            .iter()
            .map(|g| (g - first).abs())
            .fold(0.0_f32, f32::max);
        if max_diff <= 0.5 {
            (gaps.iter().sum::<f32>() / gaps.len() as f32, true)
        } else {
            (0.0, false)
        }
    };

    let (col_gap, col_gap_uniform) = uniform_or_zero(&col_gaps);
    let (row_gap, row_gap_uniform) = uniform_or_zero(&row_gaps);

    parent_style.display = BoxDisplay::Grid;
    parent_style.padding = padding;
    parent_style.gap_px = [col_gap, row_gap];
    parent_style.align_items = Some(BoxAlign::Start);
    parent_style.justify_items = Some(BoxAlign::Start);

    parent_style.grid_template_columns = col_bands
        .iter()
        .enumerate()
        .map(|(i, band)| {
            let extra = if col_gap_uniform || i + 1 >= col_bands.len() {
                0.0
            } else {
                col_gaps[i]
            };
            GridTrackSpec::Px {
                value: (band.max - band.min) + extra,
            }
        })
        .collect();
    parent_style.grid_template_rows = row_bands
        .iter()
        .enumerate()
        .map(|(i, band)| {
            let extra = if row_gap_uniform || i + 1 >= row_bands.len() {
                0.0
            } else {
                row_gaps[i]
            };
            GridTrackSpec::Px {
                value: (band.max - band.min) + extra,
            }
        })
        .collect();

    for (child, r_idx, c_idx) in assignments {
        let spec = child_nodes_by_id
            .get_mut(&child.id)
            .expect("child node inserted");
        spec.style.grid_column = [
            GridPlacementSpec::Line((c_idx + 1) as i16),
            GridPlacementSpec::Span(1),
        ];
        spec.style.grid_row = [
            GridPlacementSpec::Line((r_idx + 1) as i16),
            GridPlacementSpec::Span(1),
        ];
        spec.style.margin.left =
            BoxDimension::Px((child.bounds_px[0] - col_bands[c_idx].min).max(0.0));
        spec.style.margin.top =
            BoxDimension::Px((child.bounds_px[1] - row_bands[r_idx].min).max(0.0));
    }

    if config.single_viewport {
        ambiguities.push(LayoutAmbiguityNote {
            node_id: node.id.clone(),
            kind: LayoutAmbiguityKind::FixedVsFractionalGridTrack,
            confidence: 0.70,
            explanation: "Grid track widths are fixed px at this viewport; multi-viewport sampling is required to disambiguate `fr` vs `px` tracks.".into(),
        });
    }
    true
}

fn infer_box_node_recursive(
    node: &ObservedBoundsNode,
    is_root: bool,
    config: &InverseLayoutConfig,
    documents: &BTreeMap<String, RichTextDocumentSpec>,
    text_engine: &mut dyn UniversalTextEngine,
    ambiguities: &mut Vec<LayoutAmbiguityNote>,
) -> Result<BoxNodeSpec, String> {
    let [x, y, w, h] = node.bounds_px;
    let mut style = BoxStyleSpec {
        width: BoxDimension::Px(w),
        height: BoxDimension::Px(h),
        ..Default::default()
    };
    if is_root && (x != 0.0 || y != 0.0) {
        style.position = BoxPosition::Absolute;
        style.inset = BoxEdges {
            top: BoxDimension::Px(y),
            left: BoxDimension::Px(x),
            right: BoxDimension::Auto,
            bottom: BoxDimension::Auto,
        };
    }

    if node.children.is_empty() {
        let text_block_id = node.text_block_id.clone();
        if let Some(ref text_id) = text_block_id
            && let Some(doc) = documents.get(text_id)
            && let Ok(metrics) = text_engine.measure_text(doc, Some(w.max(1.0)))
            && (metrics.height_px.ceil() - h).abs() <= config.axis_tolerance_px * 2.0
        {
            style.height = BoxDimension::Auto;
            if config.single_viewport {
                ambiguities.push(LayoutAmbiguityNote {
                    node_id: node.id.clone(),
                    kind: LayoutAmbiguityKind::TextIntrinsicVsFixedBox,
                    confidence: 0.80,
                    explanation: format!(
                        "Leaf '{}' height ({h:.1}px) matches Parley text measurement ({:.1}px); using intrinsic auto height.",
                        node.id,
                        metrics.height_px.ceil()
                    ),
                });
            }
        }
        return Ok(BoxNodeSpec {
            id: node.id.clone(),
            style,
            intrinsic_size_px: if text_block_id.is_none() {
                Some([w, h])
            } else {
                None
            },
            text_block_id,
            children: Vec::new(),
        });
    }

    let mut child_nodes_by_id = BTreeMap::new();
    for child in &node.children {
        let inferred_child =
            infer_box_node_recursive(child, false, config, documents, text_engine, ambiguities)?;
        child_nodes_by_id.insert(child.id.clone(), inferred_child);
    }

    let child_refs: Vec<&ObservedBoundsNode> = node.children.iter().collect();
    let fits_inside =
        children_fit_inside_parent(node.bounds_px, &node.children, config.padding_tolerance_px);
    let overlaps = any_siblings_overlap(&child_refs, config.axis_tolerance_px);

    let mut sorted_x = child_refs.clone();
    sorted_x.sort_by(|a, b| {
        a.bounds_px[0]
            .total_cmp(&b.bounds_px[0])
            .then_with(|| a.bounds_px[1].total_cmp(&b.bounds_px[1]))
            .then_with(|| a.id.cmp(&b.id))
    });
    let is_row_chain = sorted_x.windows(2).all(|pair| {
        let a = pair[0].bounds_px;
        let b = pair[1].bounds_px;
        let horiz_disjoint = b[0] + config.axis_tolerance_px >= a[0] + a[2];
        let band_overlap =
            (a[1] + a[3]).min(b[1] + b[3]) - a[1].max(b[1]) > -config.axis_tolerance_px;
        horiz_disjoint && band_overlap
    });

    let mut sorted_y = child_refs;
    sorted_y.sort_by(|a, b| {
        a.bounds_px[1]
            .total_cmp(&b.bounds_px[1])
            .then_with(|| a.bounds_px[0].total_cmp(&b.bounds_px[0]))
            .then_with(|| a.id.cmp(&b.id))
    });
    let is_col_chain = sorted_y.windows(2).all(|pair| {
        let a = pair[0].bounds_px;
        let b = pair[1].bounds_px;
        let vert_disjoint = b[1] + config.axis_tolerance_px >= a[1] + a[3];
        let band_overlap =
            (a[0] + a[2]).min(b[0] + b[2]) - a[0].max(b[0]) > -config.axis_tolerance_px;
        vert_disjoint && band_overlap
    });

    let ordered_children = if fits_inside && !overlaps && is_row_chain {
        let (padding, inner) = compute_padding_and_inner(node.bounds_px, &node.children);
        infer_flex_children(
            &sorted_x,
            &mut child_nodes_by_id,
            &mut style,
            true,
            inner,
            padding,
            config,
            ambiguities,
            &node.id,
        );
        sorted_x
            .into_iter()
            .map(|c| child_nodes_by_id.remove(&c.id).expect("child exists"))
            .collect()
    } else if fits_inside && !overlaps && is_col_chain {
        let (padding, inner) = compute_padding_and_inner(node.bounds_px, &node.children);
        infer_flex_children(
            &sorted_y,
            &mut child_nodes_by_id,
            &mut style,
            false,
            inner,
            padding,
            config,
            ambiguities,
            &node.id,
        );
        sorted_y
            .into_iter()
            .map(|c| child_nodes_by_id.remove(&c.id).expect("child exists"))
            .collect()
    } else if fits_inside && !overlaps && {
        let (padding, _) = compute_padding_and_inner(node.bounds_px, &node.children);
        try_infer_grid_children(
            node,
            &mut child_nodes_by_id,
            &mut style,
            padding,
            config,
            ambiguities,
        )
    } {
        node.children
            .iter()
            .map(|c| child_nodes_by_id.remove(&c.id).expect("child exists"))
            .collect()
    } else {
        style.display = BoxDisplay::Flex;
        style.padding = BoxEdges::zero();
        ambiguities.push(LayoutAmbiguityNote {
            node_id: node.id.clone(),
            kind: LayoutAmbiguityKind::AbsoluteOverlapFallback,
            confidence: 0.90,
            explanation: "Children overlap, overflow parent, or do not fit a clean 1D flex/2D grid; preserved via BoxPosition::Absolute inset coordinates.".into(),
        });
        node.children
            .iter()
            .map(|c| {
                let mut child_spec = child_nodes_by_id.remove(&c.id).expect("child exists");
                child_spec.style.position = BoxPosition::Absolute;
                child_spec.style.inset = BoxEdges {
                    top: BoxDimension::Px(c.bounds_px[1] - y),
                    left: BoxDimension::Px(c.bounds_px[0] - x),
                    right: BoxDimension::Auto,
                    bottom: BoxDimension::Auto,
                };
                child_spec
            })
            .collect()
    };

    Ok(BoxNodeSpec {
        id: node.id.clone(),
        style,
        intrinsic_size_px: None,
        text_block_id: node.text_block_id.clone(),
        children: ordered_children,
    })
}

/// Infer a validated [`BoxLayoutSpec`] from observed bounds without external text shaping.
pub fn infer_box_layout_from_bounds(
    layout_id: &str,
    viewport_px: [f32; 2],
    root: &ObservedBoundsNode,
    config: &InverseLayoutConfig,
) -> Result<InferredBoxLayoutReport, String> {
    let empty_docs = BTreeMap::new();
    let mut no_text = NoTextEngine;
    infer_box_layout_with_text(
        layout_id,
        viewport_px,
        root,
        config,
        &empty_docs,
        &mut no_text,
    )
}

/// Infer a validated [`BoxLayoutSpec`] using [`UniversalTextEngine`] (e.g. Parley)
/// for text-backed leaves, then verify the solution through Taffy.
pub fn infer_box_layout_with_text(
    layout_id: &str,
    viewport_px: [f32; 2],
    root: &ObservedBoundsNode,
    config: &InverseLayoutConfig,
    documents: &BTreeMap<String, RichTextDocumentSpec>,
    text_engine: &mut dyn UniversalTextEngine,
) -> Result<InferredBoxLayoutReport, String> {
    if !viewport_px[0].is_finite()
        || !viewport_px[1].is_finite()
        || viewport_px[0] <= 0.0
        || viewport_px[1] <= 0.0
    {
        return Err("Viewport dimensions must be finite and positive.".into());
    }
    let mut seen = BTreeSet::new();
    let mut count = 0usize;
    validate_observed_tree(root, &mut seen, &mut count)?;

    let mut ambiguities = Vec::new();
    let root_spec =
        infer_box_node_recursive(root, true, config, documents, text_engine, &mut ambiguities)?;
    let spec = BoxLayoutSpec {
        schema_version: BOX_LAYOUT_SCHEMA_VERSION,
        id: layout_id.to_owned(),
        root: root_spec,
    };
    spec.validate()?;

    let mut text_error: Option<String> = None;
    let verified_solution =
        solve_box_layout_with_measure(&spec, viewport_px, |text_id, known_w, _| {
            if let Some(doc) = documents.get(text_id) {
                match text_engine.measure_text(doc, known_w) {
                    Ok(m) => {
                        let mw = match known_w {
                            Some(limit) if limit > 0.0 => {
                                m.width_px.min(limit).max(m.min_content_width_px.min(limit))
                            }
                            Some(_) => m.min_content_width_px,
                            None => m.max_content_width_px,
                        };
                        [mw.ceil(), m.height_px.ceil()]
                    }
                    Err(e) => {
                        if text_error.is_none() {
                            text_error = Some(e);
                        }
                        [0.0, 0.0]
                    }
                }
            } else {
                [0.0, 0.0]
            }
        })?;
    if let Some(err) = text_error {
        return Err(err);
    }

    let mut observed_map = BTreeMap::new();
    collect_observed_bounds(root, &mut observed_map);

    let mut node_errors = Vec::with_capacity(observed_map.len());
    let mut max_position_error_px = 0.0_f32;
    let mut sum_error = 0.0_f64;

    for (node_id, obs) in &observed_map {
        let solved = verified_solution
            .rects
            .get(node_id)
            .ok_or_else(|| format!("Taffy forward solution omitted node '{node_id}'."))?;
        let edge_err = (solved.x - obs[0])
            .abs()
            .max((solved.y - obs[1]).abs())
            .max((solved.width - obs[2]).abs())
            .max((solved.height - obs[3]).abs());
        max_position_error_px = max_position_error_px.max(edge_err);
        sum_error += f64::from(edge_err);
        node_errors.push(NodeFitError {
            node_id: node_id.clone(),
            max_edge_error_px: edge_err,
        });
    }

    let mean_position_error_px = (sum_error / observed_map.len().max(1) as f64) as f32;
    Ok(InferredBoxLayoutReport {
        spec,
        verified_solution,
        max_position_error_px,
        mean_position_error_px,
        node_errors,
        ambiguities,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text_engine::ParleyTextEngine;
    use doofusdock_core::{
        TEXT_ENGINE_SCHEMA_VERSION, TextAlignment, TextDirection, TextOverflow, TextStyleSpec,
    };

    fn leaf(id: &str, bounds_px: [f32; 4]) -> ObservedBoundsNode {
        ObservedBoundsNode {
            id: id.into(),
            bounds_px,
            text_block_id: None,
            children: Vec::new(),
        }
    }

    #[test]
    fn infers_flex_row_with_padding_gap_and_center_alignment_within_subpixel_error() {
        let root = ObservedBoundsNode {
            id: "toolbar".into(),
            bounds_px: [0.0, 0.0, 240.0, 48.0],
            text_block_id: None,
            children: vec![
                leaf("play", [12.0, 10.0, 60.0, 28.0]),
                leaf("stop", [80.0, 14.0, 60.0, 20.0]),
                leaf("eq", [148.0, 10.0, 80.0, 28.0]),
            ],
        };
        let report = infer_box_layout_from_bounds(
            "toolbar-flex-row",
            [240.0, 48.0],
            &root,
            &InverseLayoutConfig::default(),
        )
        .expect("flex row inference");

        assert_eq!(report.spec.root.style.display, BoxDisplay::Flex);
        assert_eq!(report.spec.root.style.flex_direction, FlexDirection::Row);
        assert_eq!(report.spec.root.style.align_items, Some(BoxAlign::Center));
        assert!((report.spec.root.style.gap_px[0] - 8.0).abs() < 0.01);
        assert!(
            report.max_position_error_px < 0.5,
            "expected < 0.5px error, got {}",
            report.max_position_error_px
        );
        assert!(
            report
                .ambiguities
                .iter()
                .any(|a| a.kind == LayoutAmbiguityKind::FixedVsFlexGrow)
        );
    }

    #[test]
    fn infers_flex_column_and_2x2_css_grid_verified_by_forward_taffy_solve() {
        let col_root = ObservedBoundsNode {
            id: "sidebar".into(),
            bounds_px: [0.0, 0.0, 120.0, 140.0],
            text_block_id: None,
            children: vec![
                leaf("header", [10.0, 10.0, 100.0, 24.0]),
                leaf("body", [10.0, 40.0, 100.0, 54.0]),
                leaf("footer", [10.0, 100.0, 100.0, 30.0]),
            ],
        };
        let col_report = infer_box_layout_from_bounds(
            "col",
            [120.0, 140.0],
            &col_root,
            &InverseLayoutConfig::default(),
        )
        .unwrap();
        assert_eq!(col_report.spec.root.style.display, BoxDisplay::Flex);
        assert_eq!(
            col_report.spec.root.style.flex_direction,
            FlexDirection::Column
        );
        assert!(col_report.max_position_error_px < 0.5);

        let grid_root = ObservedBoundsNode {
            id: "deck-grid".into(),
            bounds_px: [0.0, 0.0, 200.0, 120.0],
            text_block_id: None,
            children: vec![
                leaf("cell-00", [10.0, 10.0, 84.0, 44.0]),
                leaf("cell-01", [106.0, 10.0, 84.0, 44.0]),
                leaf("cell-10", [10.0, 66.0, 84.0, 44.0]),
                leaf("cell-11", [106.0, 66.0, 84.0, 44.0]),
            ],
        };
        let grid_report = infer_box_layout_from_bounds(
            "grid-2x2",
            [200.0, 120.0],
            &grid_root,
            &InverseLayoutConfig::default(),
        )
        .unwrap();
        assert_eq!(grid_report.spec.root.style.display, BoxDisplay::Grid);
        assert_eq!(grid_report.spec.root.style.grid_template_columns.len(), 2);
        assert_eq!(grid_report.spec.root.style.grid_template_rows.len(), 2);
        assert!(
            grid_report.max_position_error_px < 0.5,
            "grid max err = {}",
            grid_report.max_position_error_px
        );
        assert!(
            grid_report
                .ambiguities
                .iter()
                .any(|a| a.kind == LayoutAmbiguityKind::FixedVsFractionalGridTrack)
        );
    }

    #[test]
    fn infers_overlapping_siblings_as_absolute_positioned_with_ambiguity_note() {
        let root = ObservedBoundsNode {
            id: "canvas".into(),
            bounds_px: [0.0, 0.0, 180.0, 100.0],
            text_block_id: None,
            children: vec![
                leaf("card", [16.0, 16.0, 120.0, 64.0]),
                leaf("badge", [90.0, 24.0, 40.0, 20.0]),
            ],
        };
        let report = infer_box_layout_from_bounds(
            "overlap",
            [180.0, 100.0],
            &root,
            &InverseLayoutConfig::default(),
        )
        .unwrap();

        assert!(
            report
                .spec
                .root
                .children
                .iter()
                .all(|c| c.style.position == BoxPosition::Absolute)
        );
        assert!(report.max_position_error_px < 0.5);
        assert!(
            report
                .ambiguities
                .iter()
                .any(|a| a.kind == LayoutAmbiguityKind::AbsoluteOverlapFallback)
        );
    }

    #[test]
    fn infers_layout_with_parley_universal_text_engine_measurement() {
        let mut engine = ParleyTextEngine::default();
        let doc = RichTextDocumentSpec {
            schema_version: TEXT_ENGINE_SCHEMA_VERSION,
            id: "track-title".into(),
            text: "Copper Deck Master Output".into(),
            direction: TextDirection::Ltr,
            align: TextAlignment::Left,
            overflow: TextOverflow::Wrap,
            default_style: TextStyleSpec::default(),
            spans: Vec::new(),
            inline_boxes: Vec::new(),
        };
        let measured = engine
            .measure_text(&doc, Some(180.0))
            .expect("parley measure");
        let observed_h = measured.height_px.ceil();

        let mut docs = BTreeMap::new();
        docs.insert("track-title".into(), doc);

        let root = ObservedBoundsNode {
            id: "stack".into(),
            bounds_px: [0.0, 0.0, 200.0, observed_h + 52.0],
            text_block_id: None,
            children: vec![
                ObservedBoundsNode {
                    id: "title-leaf".into(),
                    bounds_px: [10.0, 10.0, 180.0, observed_h],
                    text_block_id: Some("track-title".into()),
                    children: Vec::new(),
                },
                leaf("meter-leaf", [10.0, 18.0 + observed_h, 180.0, 24.0]),
            ],
        };

        let report = infer_box_layout_with_text(
            "text-stack",
            [200.0, observed_h + 52.0],
            &root,
            &InverseLayoutConfig::default(),
            &docs,
            &mut engine,
        )
        .unwrap();

        let title_node = &report.spec.root.children[0];
        assert_eq!(title_node.id, "title-leaf");
        assert_eq!(title_node.style.height, BoxDimension::Auto);
        assert_eq!(title_node.text_block_id.as_deref(), Some("track-title"));
        assert!(report.max_position_error_px < 0.5);
        assert!(
            report
                .ambiguities
                .iter()
                .any(|a| a.kind == LayoutAmbiguityKind::TextIntrinsicVsFixedBox)
        );
    }
}
