//! Taffy-backed Flexbox, CSS Grid, Block, and positioned box layout solver.
//!
//! Translates toolkit-independent `BoxLayoutSpec` trees into deterministic
//! viewport-space `ComputedBoxLayout` rectangles and z-ordered paint lists.

use doofusdock_core::{
    BoxAlign, BoxDimension, BoxDisplay, BoxEdges, BoxJustifyContent, BoxLayoutSpec, BoxNodeSpec,
    BoxOverflow, BoxPosition, BoxStyleSpec, FlexDirection, FlexWrap, GridPlacementSpec,
    GridTrackSpec,
};
use std::collections::BTreeMap;
use taffy::prelude::*;
use taffy::style::{Overflow, Style};
use taffy::tree::{LayoutInput, LayoutOutput};

/// Resolved viewport-space layout rectangle for one `BoxNodeSpec`.
#[derive(Clone, Debug, PartialEq)]
pub struct ComputedBoxRect {
    pub id: String,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub content_width: f32,
    pub content_height: f32,
    pub z_index: i32,
    pub order: usize,
}

/// Complete computed Flexbox/Grid layout for a given viewport.
#[derive(Clone, Debug, PartialEq)]
pub struct ComputedBoxLayout {
    pub layout_id: String,
    pub viewport: [f32; 2],
    pub rects: BTreeMap<String, ComputedBoxRect>,
    /// Node IDs sorted stably by `(z_index, tree_order)` for painting & hit-testing.
    pub paint_order: Vec<String>,
}

struct NodeMeta {
    id: String,
    intrinsic_size_px: Option<[f32; 2]>,
    text_block_id: Option<String>,
    z_index: i32,
}

fn to_taffy_dim(dim: BoxDimension) -> Dimension {
    match dim {
        BoxDimension::Auto => auto(),
        BoxDimension::Px(v) => length(v),
        BoxDimension::Percent(v) => percent(v / 100.0),
    }
}

fn to_taffy_lpa(dim: BoxDimension) -> LengthPercentageAuto {
    match dim {
        BoxDimension::Auto => auto(),
        BoxDimension::Px(v) => length(v),
        BoxDimension::Percent(v) => percent(v / 100.0),
    }
}

fn to_taffy_lp(dim: BoxDimension) -> LengthPercentage {
    match dim {
        BoxDimension::Auto => zero(),
        BoxDimension::Px(v) => length(v),
        BoxDimension::Percent(v) => percent(v / 100.0),
    }
}

fn to_taffy_edges_lpa(edges: &BoxEdges) -> taffy::geometry::Rect<LengthPercentageAuto> {
    taffy::geometry::Rect {
        top: to_taffy_lpa(edges.top),
        right: to_taffy_lpa(edges.right),
        bottom: to_taffy_lpa(edges.bottom),
        left: to_taffy_lpa(edges.left),
    }
}

fn to_taffy_edges_lp(edges: &BoxEdges) -> taffy::geometry::Rect<LengthPercentage> {
    taffy::geometry::Rect {
        top: to_taffy_lp(edges.top),
        right: to_taffy_lp(edges.right),
        bottom: to_taffy_lp(edges.bottom),
        left: to_taffy_lp(edges.left),
    }
}

fn to_taffy_overflow(ov: BoxOverflow) -> Overflow {
    match ov {
        BoxOverflow::Visible => Overflow::Visible,
        BoxOverflow::Clip => Overflow::Clip,
        BoxOverflow::Hidden => Overflow::Hidden,
        BoxOverflow::Scroll => Overflow::Scroll,
    }
}

fn to_taffy_align_items(align: BoxAlign) -> AlignItems {
    match align {
        BoxAlign::Start => AlignItems::START,
        BoxAlign::End => AlignItems::END,
        BoxAlign::FlexStart => AlignItems::FLEX_START,
        BoxAlign::FlexEnd => AlignItems::FLEX_END,
        BoxAlign::Center => AlignItems::CENTER,
        BoxAlign::Baseline => AlignItems::BASELINE,
        BoxAlign::Stretch => AlignItems::STRETCH,
    }
}

fn to_taffy_justify(justify: BoxJustifyContent) -> JustifyContent {
    match justify {
        BoxJustifyContent::Start => JustifyContent::START,
        BoxJustifyContent::End => JustifyContent::END,
        BoxJustifyContent::FlexStart => JustifyContent::FLEX_START,
        BoxJustifyContent::FlexEnd => JustifyContent::FLEX_END,
        BoxJustifyContent::Center => JustifyContent::CENTER,
        BoxJustifyContent::Stretch => JustifyContent::STRETCH,
        BoxJustifyContent::SpaceBetween => JustifyContent::SPACE_BETWEEN,
        BoxJustifyContent::SpaceEvenly => JustifyContent::SPACE_EVENLY,
        BoxJustifyContent::SpaceAround => JustifyContent::SPACE_AROUND,
    }
}

fn to_taffy_track(track: GridTrackSpec) -> TrackSizingFunction {
    match track {
        GridTrackSpec::Auto => auto(),
        GridTrackSpec::Px { value } => length(value),
        GridTrackSpec::Percent { value } => percent(value / 100.0),
        GridTrackSpec::Fr { value } => fr(value),
        GridTrackSpec::MinContent => min_content(),
        GridTrackSpec::MaxContent => max_content(),
        GridTrackSpec::MinMax { min_px, max_fr } => minmax(length(min_px), fr(max_fr)),
    }
}

fn to_taffy_placement(p: GridPlacementSpec) -> GridPlacement {
    match p {
        GridPlacementSpec::Auto => auto(),
        GridPlacementSpec::Line(idx) => line(idx),
        GridPlacementSpec::Span(count) => span(count.max(1)),
    }
}

fn to_taffy_style(spec: &BoxStyleSpec) -> Style {
    Style {
        display: match spec.display {
            BoxDisplay::Flex => Display::Flex,
            BoxDisplay::Grid => Display::Grid,
            BoxDisplay::Block => Display::Block,
            BoxDisplay::None => Display::None,
        },
        position: match spec.position {
            BoxPosition::Relative => Position::Relative,
            BoxPosition::Absolute => Position::Absolute,
        },
        overflow: taffy::geometry::Point {
            x: to_taffy_overflow(spec.overflow_x),
            y: to_taffy_overflow(spec.overflow_y),
        },
        inset: to_taffy_edges_lpa(&spec.inset),
        size: Size {
            width: to_taffy_dim(spec.width),
            height: to_taffy_dim(spec.height),
        },
        min_size: Size {
            width: to_taffy_lpa(spec.min_width),
            height: to_taffy_lpa(spec.min_height),
        },
        max_size: Size {
            width: to_taffy_lpa(spec.max_width),
            height: to_taffy_lpa(spec.max_height),
        },
        aspect_ratio: spec.aspect_ratio,
        margin: to_taffy_edges_lpa(&spec.margin),
        padding: to_taffy_edges_lp(&spec.padding),
        border: to_taffy_edges_lp(&spec.border),
        align_items: spec
            .align_items
            .map(to_taffy_align_items)
            .unwrap_or(AlignItems::NORMAL),
        align_self: spec.align_self.map(to_taffy_align_items),
        align_content: spec
            .align_content
            .map(to_taffy_justify)
            .unwrap_or(AlignContent::NORMAL),
        justify_items: spec
            .justify_items
            .map(to_taffy_align_items)
            .unwrap_or(AlignItems::NORMAL),
        justify_self: spec.justify_self.map(to_taffy_align_items),
        justify_content: spec
            .justify_content
            .map(to_taffy_justify)
            .unwrap_or(JustifyContent::NORMAL),
        gap: Size {
            width: length(spec.gap_px[0]),
            height: length(spec.gap_px[1]),
        },
        flex_direction: match spec.flex_direction {
            FlexDirection::Row => taffy::FlexDirection::Row,
            FlexDirection::Column => taffy::FlexDirection::Column,
            FlexDirection::RowReverse => taffy::FlexDirection::RowReverse,
            FlexDirection::ColumnReverse => taffy::FlexDirection::ColumnReverse,
        },
        flex_wrap: match spec.flex_wrap {
            FlexWrap::NoWrap => taffy::FlexWrap::NoWrap,
            FlexWrap::Wrap => taffy::FlexWrap::Wrap,
            FlexWrap::WrapReverse => taffy::FlexWrap::WrapReverse,
        },
        flex_grow: spec.flex_grow,
        flex_shrink: spec.flex_shrink,
        flex_basis: to_taffy_dim(spec.flex_basis),
        grid_template_columns: spec
            .grid_template_columns
            .iter()
            .copied()
            .map(|t| to_taffy_track(t).into())
            .collect(),
        grid_template_rows: spec
            .grid_template_rows
            .iter()
            .copied()
            .map(|t| to_taffy_track(t).into())
            .collect(),
        grid_auto_columns: spec
            .grid_auto_columns
            .iter()
            .copied()
            .map(to_taffy_track)
            .collect(),
        grid_auto_rows: spec
            .grid_auto_rows
            .iter()
            .copied()
            .map(to_taffy_track)
            .collect(),
        grid_column: Line {
            start: to_taffy_placement(spec.grid_column[0]),
            end: to_taffy_placement(spec.grid_column[1]),
        },
        grid_row: Line {
            start: to_taffy_placement(spec.grid_row[0]),
            end: to_taffy_placement(spec.grid_row[1]),
        },
        ..Style::default()
    }
}

fn build_taffy_subtree(
    tree: &mut TaffyTree<NodeMeta>,
    node: &BoxNodeSpec,
) -> Result<NodeId, String> {
    let style = to_taffy_style(&node.style);
    let meta = NodeMeta {
        id: node.id.clone(),
        intrinsic_size_px: node.intrinsic_size_px,
        text_block_id: node.text_block_id.clone(),
        z_index: node.style.z_index,
    };
    if node.children.is_empty() {
        tree.new_leaf_with_context(style, meta)
            .map_err(|e| format!("Taffy leaf allocation failed: {e}"))
    } else {
        let mut child_ids = Vec::with_capacity(node.children.len());
        for child in &node.children {
            child_ids.push(build_taffy_subtree(tree, child)?);
        }
        let parent = tree
            .new_with_children(style, &child_ids)
            .map_err(|e| format!("Taffy container allocation failed: {e}"))?;
        tree.set_node_context(parent, Some(meta))
            .map_err(|e| format!("Taffy context attach failed: {e}"))?;
        Ok(parent)
    }
}

fn collect_computed_rects(
    tree: &TaffyTree<NodeMeta>,
    node_id: NodeId,
    parent_origin: [f32; 2],
    order_counter: &mut usize,
    rects: &mut BTreeMap<String, ComputedBoxRect>,
    paint_entries: &mut Vec<(i32, usize, String)>,
) -> Result<(), String> {
    let layout = tree
        .layout(node_id)
        .map_err(|e| format!("Taffy layout lookup failed: {e}"))?;
    let meta = tree
        .get_node_context(node_id)
        .ok_or_else(|| "Missing Taffy node metadata.".to_owned())?;

    let abs_x = parent_origin[0] + layout.location.x;
    let abs_y = parent_origin[1] + layout.location.y;
    let order = *order_counter;
    *order_counter += 1;

    rects.insert(
        meta.id.clone(),
        ComputedBoxRect {
            id: meta.id.clone(),
            x: abs_x,
            y: abs_y,
            width: layout.size.width,
            height: layout.size.height,
            content_width: layout
                .scrollable_overflow_rect
                .right()
                .max(layout.size.width),
            content_height: layout
                .scrollable_overflow_rect
                .bottom()
                .max(layout.size.height),
            z_index: meta.z_index,
            order,
        },
    );
    paint_entries.push((meta.z_index, order, meta.id.clone()));

    let children = tree
        .children(node_id)
        .map_err(|e| format!("Taffy children lookup failed: {e}"))?;
    for child in children {
        collect_computed_rects(
            tree,
            child,
            [abs_x, abs_y],
            order_counter,
            rects,
            paint_entries,
        )?;
    }
    Ok(())
}

/// Solve a `BoxLayoutSpec` (Flexbox / CSS Grid / Block / Absolute) at `viewport`.
pub fn solve_box_layout(
    spec: &BoxLayoutSpec,
    viewport: [f32; 2],
) -> Result<ComputedBoxLayout, String> {
    solve_box_layout_with_measure(spec, viewport, |_, _, _| [0.0, 0.0])
}

/// Solve a `BoxLayoutSpec` using a caller-supplied intrinsic leaf measurement callback
/// `(text_block_id, known_width, known_height) -> [width_px, height_px]`.
pub fn solve_box_layout_with_measure<F>(
    spec: &BoxLayoutSpec,
    viewport: [f32; 2],
    mut measure: F,
) -> Result<ComputedBoxLayout, String>
where
    F: FnMut(&str, Option<f32>, Option<f32>) -> [f32; 2],
{
    spec.validate()?;
    if !viewport[0].is_finite()
        || !viewport[1].is_finite()
        || viewport[0] <= 0.0
        || viewport[1] <= 0.0
    {
        return Err("Viewport dimensions must be finite and positive.".into());
    }

    let mut tree: TaffyTree<NodeMeta> = TaffyTree::new();
    let root_id = build_taffy_subtree(&mut tree, &spec.root)?;
    let avail = Size {
        width: AvailableSpace::Definite(viewport[0]),
        height: AvailableSpace::Definite(viewport[1]),
    };

    tree.compute_layout_with_measure(
        root_id,
        avail,
        |input: LayoutInput, _node_id, ctx: Option<&mut NodeMeta>, _style| {
            let known_w = input
                .known_dimensions
                .width
                .or(match input.available_space.width {
                    AvailableSpace::Definite(w) => Some(w),
                    AvailableSpace::MinContent => Some(0.0),
                    AvailableSpace::MaxContent => None,
                });
            let known_h = input.known_dimensions.height;
            let mut size = Size::ZERO;
            if let Some(meta) = ctx {
                if let Some(ref text_id) = meta.text_block_id {
                    let measured = measure(text_id, known_w, known_h);
                    size.width = measured[0].max(0.0);
                    size.height = measured[1].max(0.0);
                } else if let Some([iw, ih]) = meta.intrinsic_size_px {
                    size.width = iw;
                    size.height = ih;
                }
            }
            if let Some(kw) = input.known_dimensions.width {
                size.width = kw;
            }
            if let Some(kh) = input.known_dimensions.height {
                size.height = kh;
            }
            LayoutOutput::from_outer_size(size)
        },
    )
    .map_err(|e| format!("Taffy compute_layout failed: {e}"))?;

    let mut rects = BTreeMap::new();
    let mut paint_entries = Vec::new();
    let mut order_counter = 0usize;
    collect_computed_rects(
        &tree,
        root_id,
        [0.0, 0.0],
        &mut order_counter,
        &mut rects,
        &mut paint_entries,
    )?;
    paint_entries.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));
    let paint_order = paint_entries.into_iter().map(|(_, _, id)| id).collect();

    Ok(ComputedBoxLayout {
        layout_id: spec.id.clone(),
        viewport,
        rects,
        paint_order,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use doofusdock_core::BOX_LAYOUT_SCHEMA_VERSION;

    fn cuivre_reference_grid_spec() -> BoxLayoutSpec {
        // Multi-row asymmetric grid matching CUIVRÉ:
        // Header (44px) | Main Area (1fr) | Bottom Keyboard Dock (140px)
        // Main Area: Left Instrument Rack (240px) | Center Column (1fr) | Right Breath Panel (150px)
        // Center Column: Scope/Bore Row (170px) | Control Row (1fr: 2-col Time Sig + 2x3 Feel Cards) | Registry Bar (76px)
        let sparkline_cards: Vec<BoxNodeSpec> = (0..6)
            .map(|i| BoxNodeSpec {
                id: format!("feel_card_{i}"),
                style: BoxStyleSpec {
                    height: BoxDimension::Px(64.0),
                    ..Default::default()
                },
                ..Default::default()
            })
            .collect();

        BoxLayoutSpec {
            schema_version: BOX_LAYOUT_SCHEMA_VERSION,
            id: "cuivre-workstation".into(),
            root: BoxNodeSpec {
                id: "shell".into(),
                style: BoxStyleSpec {
                    display: BoxDisplay::Grid,
                    width: BoxDimension::Percent(100.0),
                    height: BoxDimension::Percent(100.0),
                    padding: BoxEdges::px_all(8.0),
                    gap_px: [8.0, 8.0],
                    grid_template_columns: vec![GridTrackSpec::Fr { value: 1.0 }],
                    grid_template_rows: vec![
                        GridTrackSpec::Px { value: 44.0 },
                        GridTrackSpec::Fr { value: 1.0 },
                        GridTrackSpec::Px { value: 140.0 },
                    ],
                    ..Default::default()
                },
                children: vec![
                    BoxNodeSpec {
                        id: "top_nav".into(),
                        style: BoxStyleSpec {
                            display: BoxDisplay::Flex,
                            justify_content: Some(BoxJustifyContent::SpaceBetween),
                            align_items: Some(BoxAlign::Center),
                            ..Default::default()
                        },
                        children: vec![
                            BoxNodeSpec {
                                id: "brand".into(),
                                style: BoxStyleSpec {
                                    width: BoxDimension::Px(120.0),
                                    height: BoxDimension::Px(28.0),
                                    ..Default::default()
                                },
                                ..Default::default()
                            },
                            BoxNodeSpec {
                                id: "play_demo".into(),
                                style: BoxStyleSpec {
                                    width: BoxDimension::Px(110.0),
                                    height: BoxDimension::Px(32.0),
                                    ..Default::default()
                                },
                                ..Default::default()
                            },
                        ],
                        ..Default::default()
                    },
                    BoxNodeSpec {
                        id: "body".into(),
                        style: BoxStyleSpec {
                            display: BoxDisplay::Grid,
                            gap_px: [8.0, 8.0],
                            grid_template_columns: vec![
                                GridTrackSpec::Px { value: 240.0 },
                                GridTrackSpec::Fr { value: 1.0 },
                                GridTrackSpec::Px { value: 150.0 },
                            ],
                            grid_template_rows: vec![GridTrackSpec::Fr { value: 1.0 }],
                            ..Default::default()
                        },
                        children: vec![
                            BoxNodeSpec {
                                id: "left_rack".into(),
                                ..Default::default()
                            },
                            BoxNodeSpec {
                                id: "center_col".into(),
                                style: BoxStyleSpec {
                                    display: BoxDisplay::Grid,
                                    gap_px: [8.0, 8.0],
                                    grid_template_columns: vec![GridTrackSpec::Fr { value: 1.0 }],
                                    grid_template_rows: vec![
                                        GridTrackSpec::Px { value: 170.0 },
                                        GridTrackSpec::Fr { value: 1.0 },
                                        GridTrackSpec::Px { value: 76.0 },
                                    ],
                                    ..Default::default()
                                },
                                children: vec![
                                    BoxNodeSpec {
                                        id: "bore_and_scopes".into(),
                                        ..Default::default()
                                    },
                                    BoxNodeSpec {
                                        id: "middle_controls".into(),
                                        style: BoxStyleSpec {
                                            display: BoxDisplay::Grid,
                                            gap_px: [8.0, 8.0],
                                            grid_template_columns: vec![
                                                GridTrackSpec::Fr { value: 1.0 },
                                                GridTrackSpec::Fr { value: 1.0 },
                                            ],
                                            grid_template_rows: vec![GridTrackSpec::Fr {
                                                value: 1.0,
                                            }],
                                            ..Default::default()
                                        },
                                        children: vec![
                                            BoxNodeSpec {
                                                id: "time_signature_card".into(),
                                                ..Default::default()
                                            },
                                            BoxNodeSpec {
                                                id: "swing_engine_grid".into(),
                                                style: BoxStyleSpec {
                                                    display: BoxDisplay::Grid,
                                                    gap_px: [6.0, 6.0],
                                                    grid_template_columns: vec![
                                                        GridTrackSpec::Fr { value: 1.0 },
                                                        GridTrackSpec::Fr { value: 1.0 },
                                                        GridTrackSpec::Fr { value: 1.0 },
                                                    ],
                                                    grid_template_rows: vec![
                                                        GridTrackSpec::Auto,
                                                        GridTrackSpec::Auto,
                                                    ],
                                                    ..Default::default()
                                                },
                                                children: sparkline_cards,
                                                ..Default::default()
                                            },
                                        ],
                                        ..Default::default()
                                    },
                                    BoxNodeSpec {
                                        id: "directions_registry".into(),
                                        ..Default::default()
                                    },
                                ],
                                ..Default::default()
                            },
                            BoxNodeSpec {
                                id: "breath_pressure".into(),
                                ..Default::default()
                            },
                        ],
                        ..Default::default()
                    },
                    BoxNodeSpec {
                        id: "piano_dock".into(),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            },
        }
    }

    #[test]
    fn solves_cuivre_asymmetric_grid_and_reflows_responsively() {
        let spec = cuivre_reference_grid_spec();
        let small = solve_box_layout(&spec, [1280.0, 720.0]).expect("1280x720 solves");
        let large = solve_box_layout(&spec, [1920.0, 1080.0]).expect("1920x1080 solves");

        let nav_s = &small.rects["top_nav"];
        let body_s = &small.rects["body"];
        let dock_s = &small.rects["piano_dock"];
        assert_eq!(nav_s.height, 44.0);
        assert_eq!(dock_s.height, 140.0);
        assert!(body_s.y > nav_s.y + nav_s.height);
        assert!(dock_s.y > body_s.y + body_s.height);

        let rack_l = &large.rects["left_rack"];
        let center_l = &large.rects["center_col"];
        let breath_l = &large.rects["breath_pressure"];
        assert_eq!(rack_l.width, 240.0);
        assert_eq!(breath_l.width, 150.0);
        assert!(center_l.width > small.rects["center_col"].width);

        // 6 sparkline cards arranged in 2 rows × 3 columns without overlap
        let c0 = &small.rects["feel_card_0"];
        let c1 = &small.rects["feel_card_1"];
        let c3 = &small.rects["feel_card_3"];
        assert!(c1.x > c0.x + c0.width - 0.5);
        assert!((c0.y - c1.y).abs() < 0.5);
        assert!(c3.y > c0.y + c0.height - 0.5);
        assert!((c3.x - c0.x).abs() < 0.5);
    }

    #[test]
    fn solves_flexbox_wrap_absolute_z_index_and_measure_callback() {
        let spec = BoxLayoutSpec {
            schema_version: BOX_LAYOUT_SCHEMA_VERSION,
            id: "flex-wrap-z".into(),
            root: BoxNodeSpec {
                id: "root".into(),
                style: BoxStyleSpec {
                    display: BoxDisplay::Flex,
                    flex_wrap: FlexWrap::Wrap,
                    align_items: Some(BoxAlign::Start),
                    width: BoxDimension::Px(220.0),
                    height: BoxDimension::Px(200.0),
                    gap_px: [10.0, 10.0],
                    ..Default::default()
                },
                children: vec![
                    BoxNodeSpec {
                        id: "overlay".into(),
                        style: BoxStyleSpec {
                            position: BoxPosition::Absolute,
                            z_index: 50,
                            inset: BoxEdges {
                                top: BoxDimension::Px(8.0),
                                right: BoxDimension::Px(8.0),
                                ..Default::default()
                            },
                            width: BoxDimension::Px(40.0),
                            height: BoxDimension::Px(24.0),
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                    BoxNodeSpec {
                        id: "text_a".into(),
                        text_block_id: Some("title".into()),
                        ..Default::default()
                    },
                    BoxNodeSpec {
                        id: "square".into(),
                        style: BoxStyleSpec {
                            width: BoxDimension::Px(120.0),
                            aspect_ratio: Some(2.0),
                            ..Default::default()
                        },
                        ..Default::default()
                    },
                ],
                ..Default::default()
            },
        };

        let out = solve_box_layout_with_measure(&spec, [220.0, 200.0], |id, _, _| {
            assert_eq!(id, "title");
            [110.0, 22.0]
        })
        .unwrap();

        assert_eq!(out.rects["text_a"].width, 110.0);
        assert_eq!(out.rects["text_a"].height, 22.0);
        assert_eq!(out.rects["square"].width, 120.0);
        assert_eq!(out.rects["square"].height, 60.0);
        // Second flex item wraps onto row 2 because 110 + 10 + 120 > 220
        assert!(out.rects["square"].y >= 30.0);
        // Higher z-index paints last
        assert_eq!(out.paint_order.last().map(String::as_str), Some("overlay"));
    }
}
