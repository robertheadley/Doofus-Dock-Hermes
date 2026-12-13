//! Toolkit-independent HTML/CSS box layout contract (Flexbox, CSS Grid,
//! Block, positioning, and `z_index` stacking) solved deterministically by Taffy
//! in `doofusdock-presentation`.
//!
//! Pure data contracts with zero GUI or layout-engine dependencies.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const BOX_LAYOUT_SCHEMA_VERSION: u32 = 1;
pub const MAX_BOX_LAYOUT_NODES: usize = 4096;
pub const MAX_GRID_TRACKS: usize = 128;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoxDisplay {
    #[default]
    Flex,
    Grid,
    Block,
    None,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoxPosition {
    #[default]
    Relative,
    Absolute,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoxOverflow {
    #[default]
    Visible,
    Clip,
    Hidden,
    Scroll,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlexDirection {
    #[default]
    Row,
    Column,
    RowReverse,
    ColumnReverse,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FlexWrap {
    #[default]
    NoWrap,
    Wrap,
    WrapReverse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoxAlign {
    Start,
    End,
    FlexStart,
    FlexEnd,
    Center,
    Baseline,
    Stretch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoxJustifyContent {
    Start,
    End,
    FlexStart,
    FlexEnd,
    Center,
    Stretch,
    SpaceBetween,
    SpaceEvenly,
    SpaceAround,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "unit", content = "value", rename_all = "snake_case")]
pub enum BoxDimension {
    #[default]
    Auto,
    Px(f32),
    /// Percentage in `0.0..=100.0` (e.g. `Percent(50.0)` == `50%`).
    Percent(f32),
}

/// Four-edge box spacing/insets `[top, right, bottom, left]`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoxEdges {
    #[serde(default)]
    pub top: BoxDimension,
    #[serde(default)]
    pub right: BoxDimension,
    #[serde(default)]
    pub bottom: BoxDimension,
    #[serde(default)]
    pub left: BoxDimension,
}

impl BoxEdges {
    pub fn zero() -> Self {
        Self::px_all(0.0)
    }

    pub fn all(dim: BoxDimension) -> Self {
        Self {
            top: dim,
            right: dim,
            bottom: dim,
            left: dim,
        }
    }

    pub fn px_all(px: f32) -> Self {
        Self::all(BoxDimension::Px(px))
    }

    pub fn xy(horizontal_px: f32, vertical_px: f32) -> Self {
        Self {
            top: BoxDimension::Px(vertical_px),
            right: BoxDimension::Px(horizontal_px),
            bottom: BoxDimension::Px(vertical_px),
            left: BoxDimension::Px(horizontal_px),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum GridTrackSpec {
    #[default]
    Auto,
    Px {
        value: f32,
    },
    Percent {
        value: f32,
    },
    Fr {
        value: f32,
    },
    MinContent,
    MaxContent,
    MinMax {
        min_px: f32,
        max_fr: f32,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum GridPlacementSpec {
    #[default]
    Auto,
    Line(i16),
    Span(u16),
}

/// CSS-compatible Flexbox + Grid + positioning style contract for one box node.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoxStyleSpec {
    #[serde(default)]
    pub display: BoxDisplay,
    #[serde(default)]
    pub position: BoxPosition,
    #[serde(default)]
    pub overflow_x: BoxOverflow,
    #[serde(default)]
    pub overflow_y: BoxOverflow,
    #[serde(default)]
    pub z_index: i32,
    #[serde(default)]
    pub inset: BoxEdges,
    #[serde(default)]
    pub width: BoxDimension,
    #[serde(default)]
    pub height: BoxDimension,
    #[serde(default)]
    pub min_width: BoxDimension,
    #[serde(default)]
    pub min_height: BoxDimension,
    #[serde(default)]
    pub max_width: BoxDimension,
    #[serde(default)]
    pub max_height: BoxDimension,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub aspect_ratio: Option<f32>,
    #[serde(default)]
    pub margin: BoxEdges,
    #[serde(default)]
    pub padding: BoxEdges,
    #[serde(default)]
    pub border: BoxEdges,
    #[serde(default)]
    pub flex_direction: FlexDirection,
    #[serde(default)]
    pub flex_wrap: FlexWrap,
    #[serde(default)]
    pub flex_grow: f32,
    #[serde(default = "default_one")]
    pub flex_shrink: f32,
    #[serde(default)]
    pub flex_basis: BoxDimension,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align_items: Option<BoxAlign>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align_self: Option<BoxAlign>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub align_content: Option<BoxJustifyContent>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub justify_items: Option<BoxAlign>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub justify_self: Option<BoxAlign>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub justify_content: Option<BoxJustifyContent>,
    /// `[column_gap_px, row_gap_px]`
    #[serde(default)]
    pub gap_px: [f32; 2],
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub grid_template_columns: Vec<GridTrackSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub grid_template_rows: Vec<GridTrackSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub grid_auto_columns: Vec<GridTrackSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub grid_auto_rows: Vec<GridTrackSpec>,
    /// `[start, end]`
    #[serde(default)]
    pub grid_column: [GridPlacementSpec; 2],
    /// `[start, end]`
    #[serde(default)]
    pub grid_row: [GridPlacementSpec; 2],
}

fn default_one() -> f32 {
    1.0
}

impl Default for BoxStyleSpec {
    fn default() -> Self {
        Self {
            display: BoxDisplay::Flex,
            position: BoxPosition::Relative,
            overflow_x: BoxOverflow::Visible,
            overflow_y: BoxOverflow::Visible,
            z_index: 0,
            inset: BoxEdges::default(),
            width: BoxDimension::Auto,
            height: BoxDimension::Auto,
            min_width: BoxDimension::Auto,
            min_height: BoxDimension::Auto,
            max_width: BoxDimension::Auto,
            max_height: BoxDimension::Auto,
            aspect_ratio: None,
            margin: BoxEdges::zero(),
            padding: BoxEdges::zero(),
            border: BoxEdges::zero(),
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::NoWrap,
            flex_grow: 0.0,
            flex_shrink: 1.0,
            flex_basis: BoxDimension::Auto,
            align_items: None,
            align_self: None,
            align_content: None,
            justify_items: None,
            justify_self: None,
            justify_content: None,
            gap_px: [0.0, 0.0],
            grid_template_columns: Vec::new(),
            grid_template_rows: Vec::new(),
            grid_auto_columns: Vec::new(),
            grid_auto_rows: Vec::new(),
            grid_column: [GridPlacementSpec::Auto, GridPlacementSpec::Auto],
            grid_row: [GridPlacementSpec::Auto, GridPlacementSpec::Auto],
        }
    }
}

/// One node in a hierarchical Flexbox/CSS-Grid interior layout tree.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoxNodeSpec {
    pub id: String,
    #[serde(default)]
    pub style: BoxStyleSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub intrinsic_size_px: Option<[f32; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_block_id: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<BoxNodeSpec>,
}

/// Versioned, bounded Flexbox/CSS-Grid layout document.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoxLayoutSpec {
    pub schema_version: u32,
    pub id: String,
    pub root: BoxNodeSpec,
}

fn validate_dimension(dim: BoxDimension, ctx: &str) -> Result<(), String> {
    match dim {
        BoxDimension::Auto => Ok(()),
        BoxDimension::Px(v) | BoxDimension::Percent(v) => {
            if !v.is_finite() {
                Err(format!("{ctx} contains non-finite dimension."))
            } else {
                Ok(())
            }
        }
    }
}

fn validate_edges(edges: &BoxEdges, ctx: &str) -> Result<(), String> {
    validate_dimension(edges.top, ctx)?;
    validate_dimension(edges.right, ctx)?;
    validate_dimension(edges.bottom, ctx)?;
    validate_dimension(edges.left, ctx)
}

fn validate_tracks(tracks: &[GridTrackSpec], ctx: &str) -> Result<(), String> {
    if tracks.len() > MAX_GRID_TRACKS {
        return Err(format!(
            "{ctx} exceeds MAX_GRID_TRACKS ({MAX_GRID_TRACKS})."
        ));
    }
    for track in tracks {
        match *track {
            GridTrackSpec::Auto | GridTrackSpec::MinContent | GridTrackSpec::MaxContent => {}
            GridTrackSpec::Px { value }
            | GridTrackSpec::Percent { value }
            | GridTrackSpec::Fr { value } => {
                if !value.is_finite() || value < 0.0 {
                    return Err(format!("{ctx} track value must be finite and >= 0."));
                }
            }
            GridTrackSpec::MinMax { min_px, max_fr } => {
                if !min_px.is_finite() || min_px < 0.0 || !max_fr.is_finite() || max_fr < 0.0 {
                    return Err(format!("{ctx} minmax bounds must be finite and >= 0."));
                }
            }
        }
    }
    Ok(())
}

fn validate_box_node(
    node: &BoxNodeSpec,
    seen_ids: &mut BTreeSet<String>,
    node_count: &mut usize,
) -> Result<(), String> {
    if node.id.trim().is_empty() || node.id.len() > 128 {
        return Err("BoxNodeSpec requires a non-empty id up to 128 bytes.".into());
    }
    if !seen_ids.insert(node.id.clone()) {
        return Err(format!("Duplicate BoxNodeSpec id '{}'.", node.id));
    }
    *node_count += 1;
    if *node_count > MAX_BOX_LAYOUT_NODES {
        return Err(format!(
            "BoxLayoutSpec exceeds MAX_BOX_LAYOUT_NODES ({MAX_BOX_LAYOUT_NODES})."
        ));
    }

    let st = &node.style;
    let ctx = format!("BoxNodeSpec '{}'", node.id);
    validate_edges(&st.inset, &ctx)?;
    validate_edges(&st.margin, &ctx)?;
    validate_edges(&st.padding, &ctx)?;
    validate_edges(&st.border, &ctx)?;
    validate_dimension(st.width, &ctx)?;
    validate_dimension(st.height, &ctx)?;
    validate_dimension(st.min_width, &ctx)?;
    validate_dimension(st.min_height, &ctx)?;
    validate_dimension(st.max_width, &ctx)?;
    validate_dimension(st.max_height, &ctx)?;
    validate_dimension(st.flex_basis, &ctx)?;
    if let Some(ar) = st.aspect_ratio
        && (!ar.is_finite() || ar <= 0.0)
    {
        return Err(format!("{ctx} aspect_ratio must be finite and > 0."));
    }
    if !st.flex_grow.is_finite()
        || st.flex_grow < 0.0
        || !st.flex_shrink.is_finite()
        || st.flex_shrink < 0.0
    {
        return Err(format!(
            "{ctx} flex_grow/flex_shrink must be finite and >= 0."
        ));
    }
    if !st.gap_px.iter().all(|g| g.is_finite() && *g >= 0.0) {
        return Err(format!("{ctx} gap_px must be finite and >= 0."));
    }
    validate_tracks(&st.grid_template_columns, &ctx)?;
    validate_tracks(&st.grid_template_rows, &ctx)?;
    validate_tracks(&st.grid_auto_columns, &ctx)?;
    validate_tracks(&st.grid_auto_rows, &ctx)?;

    if let Some([w, h]) = node.intrinsic_size_px
        && (!w.is_finite() || w < 0.0 || !h.is_finite() || h < 0.0)
    {
        return Err(format!("{ctx} intrinsic_size_px must be finite and >= 0."));
    }
    for child in &node.children {
        validate_box_node(child, seen_ids, node_count)?;
    }
    Ok(())
}

impl BoxLayoutSpec {
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != BOX_LAYOUT_SCHEMA_VERSION {
            return Err(format!(
                "Unsupported BoxLayoutSpec schema_version {}; expected {BOX_LAYOUT_SCHEMA_VERSION}.",
                self.schema_version
            ));
        }
        if self.id.trim().is_empty() || self.id.len() > 128 {
            return Err("BoxLayoutSpec requires non-empty id up to 128 bytes.".into());
        }
        let mut seen = BTreeSet::new();
        let mut count = 0usize;
        validate_box_node(&self.root, &mut seen, &mut count)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_and_round_trips_grid_and_flex_spec() {
        let spec = BoxLayoutSpec {
            schema_version: BOX_LAYOUT_SCHEMA_VERSION,
            id: "cuivre-grid".into(),
            root: BoxNodeSpec {
                id: "root".into(),
                style: BoxStyleSpec {
                    display: BoxDisplay::Grid,
                    grid_template_columns: vec![
                        GridTrackSpec::Px { value: 240.0 },
                        GridTrackSpec::Fr { value: 1.0 },
                        GridTrackSpec::Px { value: 160.0 },
                    ],
                    gap_px: [8.0, 8.0],
                    ..Default::default()
                },
                children: vec![
                    BoxNodeSpec {
                        id: "sidebar".into(),
                        ..Default::default()
                    },
                    BoxNodeSpec {
                        id: "stage".into(),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            },
        };
        spec.validate().expect("valid spec");
        let json = serde_json::to_string(&spec).unwrap();
        let decoded: BoxLayoutSpec = serde_json::from_str(&json).unwrap();
        assert_eq!(spec, decoded);
    }

    #[test]
    fn rejects_duplicate_node_ids_and_negative_fr() {
        let dup = BoxLayoutSpec {
            schema_version: BOX_LAYOUT_SCHEMA_VERSION,
            id: "bad".into(),
            root: BoxNodeSpec {
                id: "same".into(),
                children: vec![BoxNodeSpec {
                    id: "same".into(),
                    ..Default::default()
                }],
                ..Default::default()
            },
        };
        assert!(dup.validate().is_err());

        let neg = BoxLayoutSpec {
            schema_version: BOX_LAYOUT_SCHEMA_VERSION,
            id: "bad-fr".into(),
            root: BoxNodeSpec {
                id: "root".into(),
                style: BoxStyleSpec {
                    display: BoxDisplay::Grid,
                    grid_template_columns: vec![GridTrackSpec::Fr { value: -1.0 }],
                    ..Default::default()
                },
                ..Default::default()
            },
        };
        assert!(neg.validate().is_err());
    }
}
