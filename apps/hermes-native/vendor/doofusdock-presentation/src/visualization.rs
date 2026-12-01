//! Toolkit-neutral declarative visualization grammar.
//!
//! Specs bind typed fields from an existing data source to shared marks,
//! coordinate systems, scales, transforms, interaction intents and accessible
//! alternatives. They do not own dataflow execution or paint pixels; adapters
//! resolve data and render the validated composition.

use crate::Box2;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const VISUALIZATION_SPEC_VERSION: u32 = 1;
pub const MAX_VISUALIZATION_FIELDS: usize = 256;
pub const MAX_VISUALIZATION_LAYERS: usize = 64;
pub const MAX_LAYER_ENCODINGS: usize = 16;
pub const MAX_VISUALIZATION_TRANSFORMS: usize = 32;
pub const MAX_VISUALIZATION_ROWS: u64 = 10_000_000;
pub const MAX_VISUALIZATION_COMPILE_ROWS: usize = 100_000;
pub const MAX_VISUALIZATION_OUTPUT_MARKS: usize = 100_000;
pub const MAX_COMPILED_GEOMETRY_VERTICES: usize = 1_000_000;
pub const MAX_COMPILED_TEXT_BYTES: usize = 16 * 1024 * 1024;
const MAX_ID_BYTES: usize = 128;
const MAX_NUMERIC_DOMAIN: f64 = 1.0e12;
const MAX_DATUM_TEXT_BYTES: usize = 4096;
const MAX_TICK_LABEL_BYTES: usize = 64;

/// Declarative composition referencing a host/dataflow-owned source.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VisualizationSpec {
    pub schema_version: u32,
    pub id: String,
    /// Stable UCM archetype capability ID. Resolution is performed by the host.
    pub archetype_id: String,
    pub source: VisualizationDataSource,
    pub coordinates: VisualizationCoordinates,
    pub layers: Vec<VisualizationLayer>,
    #[serde(default)]
    pub interactions: Vec<VisualizationInteraction>,
    #[serde(default)]
    pub missing_data: MissingDataPolicy,
    pub accessibility: VisualizationAccessibility,
    pub provenance: VisualizationProvenance,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MissingDataPolicy {
    /// Omit rows with missing or null values on the mapped mark channels.
    #[default]
    SkipRow,
    /// Fail compilation when any required mark channel is missing.
    Reject,
}

/// One application-owned row, keyed by the schema field IDs in the spec.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct VisualizationRecord(pub BTreeMap<String, VisualizationDatum>);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "snake_case")]
pub enum VisualizationDatum {
    Number(f64),
    Text(String),
    Boolean(bool),
    Geometry(Vec<[f64; 2]>),
    Null,
}

/// Bounded, renderer-independent geometry emitted by the presentation compiler.
#[derive(Clone, Debug, PartialEq)]
pub struct CompiledVisualization {
    pub bounds: Box2,
    pub marks: Vec<CompiledVisualizationMark>,
    pub axes: Vec<CompiledVisualizationAxis>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CompiledVisualizationAxis {
    pub channel: VisualizationChannel,
    pub field_id: String,
    pub unit: Option<String>,
    pub ticks: Vec<CompiledVisualizationTick>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CompiledVisualizationTick {
    pub position: f64,
    pub label: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct CompiledVisualizationMark {
    pub layer_id: String,
    pub layer_index: usize,
    pub primitive: VisualizationPrimitive,
}

#[derive(Clone, Debug, PartialEq)]
pub enum VisualizationPrimitive {
    Point { center: [f64; 2], radius: f64 },
    Polyline { points: Vec<[f64; 2]> },
    Rect { bounds: Box2 },
    Polygon { vertices: Vec<[f64; 2]> },
    Rule { start: [f64; 2], end: [f64; 2] },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VisualizationDataSource {
    /// Reference into the application's existing typed dataflow graph.
    pub source_id: String,
    pub fields: Vec<VisualizationField>,
    /// Maximum records the adapter may materialize for a non-streaming view.
    pub max_rows: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VisualizationField {
    pub id: String,
    pub value_type: VisualizationValueType,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VisualizationValueType {
    Quantitative,
    Temporal,
    Categorical,
    Ordinal,
    Boolean,
    Text,
    Longitude,
    Latitude,
    GeographicGeometry,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VisualizationCoordinates {
    Cartesian,
    Polar,
    Geographic { projection: GeographicProjection },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GeographicProjection {
    Equirectangular,
    Mercator,
    EqualEarth,
    Orthographic,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VisualizationLayer {
    pub id: String,
    pub mark: VisualizationMark,
    pub encodings: Vec<VisualizationEncoding>,
    #[serde(default)]
    pub transforms: Vec<VisualizationTransform>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VisualizationMark {
    Point,
    Line,
    Polyline,
    Rect,
    Area,
    Arc,
    Sector,
    Ribbon,
    Cell,
    Contour,
    Vector,
    Glyph,
    Text,
    Rule,
    Polygon,
    Mesh,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VisualizationEncoding {
    pub channel: VisualizationChannel,
    pub field_id: String,
    pub scale: VisualizationScale,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VisualizationChannel {
    X,
    Y,
    X2,
    Y2,
    Color,
    Size,
    Shape,
    Angle,
    Radius,
    Text,
    Detail,
    Order,
    Row,
    Column,
    Longitude,
    Latitude,
    Geometry,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum VisualizationScale {
    Linear {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        domain: Option<[f64; 2]>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        range: Option<[f64; 2]>,
    },
    Log {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        domain: Option<[f64; 2]>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        range: Option<[f64; 2]>,
    },
    Symlog {
        constant: f64,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        domain: Option<[f64; 2]>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        range: Option<[f64; 2]>,
    },
    Time,
    Band,
    Point,
    Ordinal,
    SequentialColor,
    DivergingColor {
        center: f64,
    },
    Identity,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum VisualizationTransform {
    FilterNulls {
        field_id: String,
    },
    Sort {
        field_id: String,
        descending: bool,
    },
    Aggregate {
        field_id: String,
        operation: AggregateOperation,
    },
    Bin {
        field_id: String,
        bins: u16,
    },
    Stack {
        field_id: String,
        normalize: bool,
    },
    Jitter {
        field_id: String,
        seed: u64,
        amplitude: f64,
    },
    Sample {
        limit: u32,
        seed: u64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AggregateOperation {
    Count,
    Sum,
    Mean,
    Min,
    Max,
    Median,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VisualizationInteraction {
    Tooltip,
    Crosshair,
    Zoom,
    Pan,
    Brush,
    Selection,
    KeyboardNavigation,
    SeriesToggle,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VisualizationAccessibility {
    pub summary: String,
    /// Ordered field IDs for an equivalent keyboard- and screen-reader-friendly table.
    pub data_table_fields: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VisualizationProvenance {
    pub description: String,
    #[serde(default)]
    pub source_refs: Vec<String>,
}

impl VisualizationSpec {
    /// Compile a Cartesian subset into deterministic, bounded primitive geometry.
    /// The function does not mutate the source rows or allocate based on an
    /// unvalidated input count.
    pub fn compile_cartesian(
        &self,
        rows: &[VisualizationRecord],
        bounds: Box2,
    ) -> Result<CompiledVisualization, String> {
        self.validate()?;
        if self.coordinates != VisualizationCoordinates::Cartesian {
            return Err(
                "Current visualization geometry compiler supports Cartesian coordinates only."
                    .into(),
            );
        }
        if !bounds.valid() || bounds.w <= 0.0 || bounds.h <= 0.0 {
            return Err(
                "Visualization output bounds must be finite and have positive area.".into(),
            );
        }
        if rows.len() > MAX_VISUALIZATION_COMPILE_ROWS || rows.len() as u64 > self.source.max_rows {
            return Err(format!(
                "Visualization input row count exceeds the compile bound ({} rows, limit {}).",
                rows.len(),
                MAX_VISUALIZATION_COMPILE_ROWS.min(self.source.max_rows as usize)
            ));
        }
        let fields: BTreeMap<&str, &VisualizationField> = self
            .source
            .fields
            .iter()
            .map(|field| (field.id.as_str(), field))
            .collect();
        let mut geometry_vertices = 0usize;
        let mut text_bytes = 0usize;
        for (row_index, row) in rows.iter().enumerate() {
            for (field_id, value) in &row.0 {
                let field = fields.get(field_id.as_str()).ok_or_else(|| {
                    format!("Visualization row {row_index} contains unknown field '{field_id}'.")
                })?;
                if !datum_matches_field(value, field.value_type) {
                    return Err(format!(
                        "Visualization row {row_index} value for '{}' does not match {:?}.",
                        field.id, field.value_type
                    ));
                }
                match value {
                    VisualizationDatum::Geometry(vertices) => {
                        geometry_vertices = geometry_vertices.saturating_add(vertices.len());
                        if geometry_vertices > MAX_COMPILED_GEOMETRY_VERTICES {
                            return Err(format!(
                                "Visualization input geometry exceeds the {MAX_COMPILED_GEOMETRY_VERTICES}-vertex compile limit."
                            ));
                        }
                    }
                    VisualizationDatum::Text(text) => {
                        text_bytes = text_bytes.saturating_add(text.len());
                        if text.len() > MAX_DATUM_TEXT_BYTES || text_bytes > MAX_COMPILED_TEXT_BYTES
                        {
                            return Err(format!(
                                "Visualization input text exceeds its per-value or {}-byte aggregate bound.",
                                MAX_COMPILED_TEXT_BYTES
                            ));
                        }
                    }
                    _ => {}
                }
            }
        }

        let mut output = Vec::new();
        let mut axes: BTreeMap<VisualizationChannel, CompiledVisualizationAxis> = BTreeMap::new();
        for (layer_index, layer) in self.layers.iter().enumerate() {
            let channels: BTreeMap<_, _> = layer
                .encodings
                .iter()
                .map(|encoding| (encoding.channel, encoding))
                .collect();
            let supported_channels: &[VisualizationChannel] = match layer.mark {
                VisualizationMark::Point => &[
                    VisualizationChannel::X,
                    VisualizationChannel::Y,
                    VisualizationChannel::Size,
                ],
                VisualizationMark::Line | VisualizationMark::Polyline => &[
                    VisualizationChannel::X,
                    VisualizationChannel::Y,
                    VisualizationChannel::Order,
                ],
                VisualizationMark::Rect => &[
                    VisualizationChannel::X,
                    VisualizationChannel::Y,
                    VisualizationChannel::X2,
                    VisualizationChannel::Y2,
                ],
                VisualizationMark::Area => &[VisualizationChannel::X, VisualizationChannel::Y],
                VisualizationMark::Rule => &[
                    VisualizationChannel::X,
                    VisualizationChannel::Y,
                    VisualizationChannel::X2,
                    VisualizationChannel::Y2,
                ],
                mark => {
                    return Err(format!(
                        "Visualization mark {mark:?} has no geometry compiler yet."
                    ));
                }
            };
            if let Some(channel) = channels
                .keys()
                .find(|channel| !supported_channels.contains(channel))
            {
                return Err(format!(
                    "Visualization channel {channel:?} has no geometry compiler for {:?} marks.",
                    layer.mark
                ));
            }
            let x_encoding = channels
                .get(&VisualizationChannel::X)
                .ok_or_else(|| format!("Layer '{}' requires an X encoding.", layer.id))?;
            let y_encoding = channels
                .get(&VisualizationChannel::Y)
                .ok_or_else(|| format!("Layer '{}' requires a Y encoding.", layer.id))?;
            let x_field = fields[x_encoding.field_id.as_str()];
            let y_field = fields[y_encoding.field_id.as_str()];
            let mut layer_rows = rows.to_vec();
            for transform in &layer.transforms {
                if let VisualizationTransform::Jitter { field_id, .. } = transform
                    && field_id != &x_field.id
                    && field_id != &y_field.id
                {
                    return Err(format!(
                        "Jitter transform on '{field_id}' is unsupported unless it encodes X or Y."
                    ));
                }
            }
            let mut indices: Vec<usize> = (0..layer_rows.len()).collect();
            let stack_baselines = apply_supported_transforms(
                &mut indices,
                &mut layer_rows,
                &layer.transforms,
                &x_field.id,
                &y_field.id,
                layer.mark,
            )?;
            let rows = &layer_rows;
            let mut x_map = AxisMap::build(x_encoding, x_field, rows, &indices, bounds, true)?;
            let mut y_map = AxisMap::build(y_encoding, y_field, rows, &indices, bounds, false)?;
            let has_rect_extents = channels.contains_key(&VisualizationChannel::X2)
                && channels.contains_key(&VisualizationChannel::Y2);
            if layer.mark == VisualizationMark::Rect && !has_rect_extents && x_map.is_categorical()
            {
                y_map.include_zero_baseline()?;
            }
            if layer.mark == VisualizationMark::Rect && !has_rect_extents && y_map.is_categorical()
            {
                x_map.include_zero_baseline()?;
            }
            for axis in [
                x_map.axis(VisualizationChannel::X, x_field),
                y_map.axis(VisualizationChannel::Y, y_field),
            ] {
                if let Some(existing) = axes.get(&axis.channel) {
                    if existing != &axis {
                        return Err(format!(
                            "Layer '{}' conflicts with the shared {:?} axis; independent facet scales are not yet supported.",
                            layer.id, axis.channel
                        ));
                    }
                } else {
                    axes.insert(axis.channel, axis);
                }
            }
            let numeric_size = channels
                .get(&VisualizationChannel::Size)
                .map(|encoding| {
                    let field = fields[encoding.field_id.as_str()];
                    AxisMap::numeric_range(encoding, field, rows, &indices, [2.0, 12.0])
                })
                .transpose()?;
            let mut points = Vec::with_capacity(indices.len().min(MAX_VISUALIZATION_OUTPUT_MARKS));
            for index in &indices {
                let row = &rows[*index];
                let x = x_map.map_row_with_offset(
                    row,
                    jitter_offset(&layer.transforms, &x_field.id, *index),
                );
                let y = y_map.map_row_with_offset(
                    row,
                    jitter_offset(&layer.transforms, &y_field.id, *index),
                );
                let (Some(x), Some(y)) = (x?, y?) else {
                    if self.missing_data == MissingDataPolicy::Reject {
                        return Err(format!(
                            "Layer '{}' row {} has a missing X or Y value.",
                            layer.id, index
                        ));
                    }
                    continue;
                };
                points.push((*index, [x, y]));
            }
            match layer.mark {
                VisualizationMark::Point => {
                    for (row_index, center) in points {
                        let radius = if let Some(size_map) = &numeric_size {
                            size_map
                                .map_row(&rows[row_index])?
                                .unwrap_or(3.0)
                                .clamp(1.0, 20.0)
                        } else {
                            3.0
                        };
                        push_mark(
                            &mut output,
                            layer,
                            layer_index,
                            VisualizationPrimitive::Point { center, radius },
                        )?;
                    }
                }
                VisualizationMark::Line | VisualizationMark::Polyline => {
                    if let Some(order) = channels.get(&VisualizationChannel::Order) {
                        points.sort_by(|(a, _), (b, _)| {
                            compare_datum(
                                rows[*a].0.get(&order.field_id),
                                rows[*b].0.get(&order.field_id),
                            )
                        });
                    }
                    if points.len() >= 2 {
                        push_mark(
                            &mut output,
                            layer,
                            layer_index,
                            VisualizationPrimitive::Polyline {
                                points: points.into_iter().map(|(_, point)| point).collect(),
                            },
                        )?;
                    }
                }
                VisualizationMark::Rect => {
                    compile_rect_marks(
                        &mut output,
                        RectCompileContext {
                            layer,
                            layer_index,
                            channels: &channels,
                            fields: &fields,
                            rows,
                            indices: &indices,
                            points: &points,
                            x_map: &x_map,
                            y_map: &y_map,
                            stack_baselines: &stack_baselines,
                            bounds,
                        },
                    )?;
                }
                VisualizationMark::Area => {
                    if points.len() >= 2 {
                        let baseline = y_map.map_number(0.0)?;
                        let mut vertices: Vec<_> = points.iter().map(|(_, p)| *p).collect();
                        vertices.push([points.last().unwrap().1[0], baseline]);
                        vertices.push([points[0].1[0], baseline]);
                        push_mark(
                            &mut output,
                            layer,
                            layer_index,
                            VisualizationPrimitive::Polygon { vertices },
                        )?;
                    }
                }
                VisualizationMark::Rule => {
                    let x2 = channels.get(&VisualizationChannel::X2);
                    let y2 = channels.get(&VisualizationChannel::Y2);
                    if let (Some(x2), Some(y2)) = (x2, y2) {
                        let x2_field = fields[x2.field_id.as_str()];
                        let y2_field = fields[y2.field_id.as_str()];
                        let x2_map = AxisMap::build(x2, x2_field, rows, &indices, bounds, true)?;
                        let y2_map = AxisMap::build(y2, y2_field, rows, &indices, bounds, false)?;
                        for (row_index, start) in &points {
                            if let (Some(end_x), Some(end_y)) = (
                                x2_map.map_row(&rows[*row_index])?,
                                y2_map.map_row(&rows[*row_index])?,
                            ) {
                                push_mark(
                                    &mut output,
                                    layer,
                                    layer_index,
                                    VisualizationPrimitive::Rule {
                                        start: *start,
                                        end: [end_x, end_y],
                                    },
                                )?;
                            }
                        }
                    } else {
                        return Err(format!(
                            "Rule layer '{}' requires X2 and Y2 encodings.",
                            layer.id
                        ));
                    }
                }
                _ => unreachable!("unsupported marks return before compilation"),
            }
        }
        Ok(CompiledVisualization {
            bounds,
            marks: output,
            axes: axes.into_values().collect(),
        })
    }

    /// Validate stable identities, field bindings, coordinate compatibility, scale
    /// domains, deterministic transform bounds and accessible data alternatives.
    pub fn validate(&self) -> Result<(), String> {
        if self.schema_version != VISUALIZATION_SPEC_VERSION {
            return Err(format!(
                "Unsupported visualization schema version {}; expected {VISUALIZATION_SPEC_VERSION}.",
                self.schema_version
            ));
        }
        validate_id("spec id", &self.id)?;
        validate_id("archetype id", &self.archetype_id)?;
        validate_id("data source id", &self.source.source_id)?;
        if self.source.max_rows == 0 || self.source.max_rows > MAX_VISUALIZATION_ROWS {
            return Err(format!(
                "Visualization max_rows must be within 1..={MAX_VISUALIZATION_ROWS}."
            ));
        }
        if self.source.fields.is_empty() || self.source.fields.len() > MAX_VISUALIZATION_FIELDS {
            return Err(format!(
                "Visualization field count must be within 1..={MAX_VISUALIZATION_FIELDS}."
            ));
        }
        let mut fields = std::collections::BTreeMap::new();
        for field in &self.source.fields {
            validate_id("field id", &field.id)?;
            if fields.insert(field.id.as_str(), field).is_some() {
                return Err(format!("Duplicate visualization field '{}'.", field.id));
            }
            if let Some(unit) = &field.unit
                && (unit.trim().is_empty() || unit.len() > MAX_ID_BYTES)
            {
                return Err(format!("Field '{}' has an invalid unit token.", field.id));
            }
        }
        if self.layers.is_empty() || self.layers.len() > MAX_VISUALIZATION_LAYERS {
            return Err(format!(
                "Visualization layer count must be within 1..={MAX_VISUALIZATION_LAYERS}."
            ));
        }
        let mut layer_ids = BTreeSet::new();
        for layer in &self.layers {
            validate_id("layer id", &layer.id)?;
            if !layer_ids.insert(layer.id.as_str()) {
                return Err(format!("Duplicate visualization layer '{}'.", layer.id));
            }
            if layer.encodings.is_empty() || layer.encodings.len() > MAX_LAYER_ENCODINGS {
                return Err(format!(
                    "Layer '{}' encoding count must be within 1..={MAX_LAYER_ENCODINGS}.",
                    layer.id
                ));
            }
            if layer.transforms.len() > MAX_VISUALIZATION_TRANSFORMS {
                return Err(format!(
                    "Layer '{}' exceeds the {MAX_VISUALIZATION_TRANSFORMS} transform limit.",
                    layer.id
                ));
            }
            if layer
                .transforms
                .iter()
                .enumerate()
                .any(|(index, transform)| {
                    matches!(transform, VisualizationTransform::Stack { .. })
                        && index + 1 != layer.transforms.len()
                })
            {
                return Err(format!(
                    "Stack transform in layer '{}' must be the final transform.",
                    layer.id
                ));
            }
            let mut channels = BTreeSet::new();
            for encoding in &layer.encodings {
                if !channels.insert(encoding.channel) {
                    return Err(format!(
                        "Layer '{}' binds channel {:?} more than once.",
                        layer.id, encoding.channel
                    ));
                }
                let field = fields.get(encoding.field_id.as_str()).ok_or_else(|| {
                    format!(
                        "Layer '{}' channel {:?} references unknown field '{}'.",
                        layer.id, encoding.channel, encoding.field_id
                    )
                })?;
                validate_encoding(encoding, field)?;
            }
            let has_longitude = channels.contains(&VisualizationChannel::Longitude);
            let has_latitude = channels.contains(&VisualizationChannel::Latitude);
            let has_geometry = channels.contains(&VisualizationChannel::Geometry);
            match self.coordinates {
                VisualizationCoordinates::Geographic { .. }
                    if !(has_geometry || (has_longitude && has_latitude)) =>
                {
                    return Err(format!(
                        "Geographic layer '{}' needs a geometry encoding or longitude/latitude pair.",
                        layer.id
                    ));
                }
                VisualizationCoordinates::Cartesian | VisualizationCoordinates::Polar
                    if has_longitude || has_latitude || has_geometry =>
                {
                    return Err(format!(
                        "Non-geographic layer '{}' cannot use geographic encoding channels.",
                        layer.id
                    ));
                }
                _ => {}
            }
            let x_encoding = layer
                .encodings
                .iter()
                .find(|encoding| encoding.channel == VisualizationChannel::X);
            let y_encoding = layer
                .encodings
                .iter()
                .find(|encoding| encoding.channel == VisualizationChannel::Y);
            for transform in &layer.transforms {
                let (field_id, quantitative) = match transform {
                    VisualizationTransform::FilterNulls { field_id }
                    | VisualizationTransform::Sort { field_id, .. } => (field_id, false),
                    VisualizationTransform::Aggregate {
                        field_id,
                        operation: _,
                    } => (field_id, true),
                    VisualizationTransform::Bin { field_id, bins } => {
                        if !(1..=4096).contains(bins) {
                            return Err("Bin transform count must be within 1..=4096.".into());
                        }
                        (field_id, true)
                    }
                    VisualizationTransform::Stack { field_id, .. } => (field_id, true),
                    VisualizationTransform::Jitter {
                        field_id,
                        amplitude,
                        ..
                    } => {
                        if !amplitude.is_finite() || *amplitude < 0.0 || *amplitude > 1.0 {
                            return Err("Jitter amplitude must be finite and within 0..=1.".into());
                        }
                        (field_id, true)
                    }
                    VisualizationTransform::Sample { limit, .. } => {
                        if *limit == 0 || u64::from(*limit) > self.source.max_rows {
                            return Err(
                                "Sample limit must fit within the declared source row bound."
                                    .into(),
                            );
                        }
                        continue;
                    }
                };
                let field = fields
                    .get(field_id.as_str())
                    .ok_or_else(|| format!("Transform references unknown field '{field_id}'."))?;
                if quantitative && field.value_type != VisualizationValueType::Quantitative {
                    return Err(format!(
                        "Transform on '{}' requires a quantitative field.",
                        field.id
                    ));
                }
                match transform {
                    VisualizationTransform::Aggregate { field_id, .. }
                    | VisualizationTransform::Stack { field_id, .. }
                        if y_encoding.is_none_or(|y| field_id != &y.field_id) =>
                    {
                        return Err(format!(
                            "Aggregate and stack transforms must target the layer's Y field (currently {:?}).",
                            y_encoding.map(|encoding| encoding.field_id.as_str())
                        ));
                    }
                    VisualizationTransform::Bin { field_id, .. }
                        if x_encoding.is_none_or(|x| field_id != &x.field_id)
                            && y_encoding.is_none_or(|y| field_id != &y.field_id) =>
                    {
                        return Err(format!(
                            "Bin transform field '{field_id}' must be bound to X or Y in layer '{}'.",
                            layer.id
                        ));
                    }
                    VisualizationTransform::Stack { .. } => {
                        let x_field =
                            x_encoding.and_then(|encoding| fields.get(encoding.field_id.as_str()));
                        if layer.mark != VisualizationMark::Rect
                            || !x_field.is_some_and(|field| {
                                matches!(
                                    field.value_type,
                                    VisualizationValueType::Categorical
                                        | VisualizationValueType::Ordinal
                                        | VisualizationValueType::Text
                                        | VisualizationValueType::Boolean
                                )
                            })
                        {
                            return Err(format!(
                                "Stack transform in layer '{}' requires a rect mark with a categorical X field.",
                                layer.id
                            ));
                        }
                    }
                    _ => {}
                }
            }
        }
        if self.accessibility.summary.trim().is_empty()
            || self.accessibility.summary.len() > 4096
            || self.accessibility.data_table_fields.is_empty()
        {
            return Err(
                "Visualization needs a bounded summary and table alternative fields.".into(),
            );
        }
        let mut table_fields = BTreeSet::new();
        for field in &self.accessibility.data_table_fields {
            if !fields.contains_key(field.as_str()) || !table_fields.insert(field.as_str()) {
                return Err(format!(
                    "Accessibility table field '{field}' is unknown or duplicated."
                ));
            }
        }
        if self.provenance.description.trim().is_empty()
            || self.provenance.description.len() > 4096
            || self.provenance.source_refs.len() > 64
            || self
                .provenance
                .source_refs
                .iter()
                .any(|r| r.trim().is_empty() || r.len() > 2048)
        {
            return Err("Visualization provenance is empty or exceeds its bounds.".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug)]
enum AxisMap {
    Numeric {
        field_id: String,
        scale: VisualizationScale,
        domain: [f64; 2],
        domain_explicit: bool,
        range: [f64; 2],
    },
    Categorical {
        field_id: String,
        domain: Vec<String>,
        range: [f64; 2],
    },
}

impl AxisMap {
    fn build(
        encoding: &VisualizationEncoding,
        field: &VisualizationField,
        rows: &[VisualizationRecord],
        indices: &[usize],
        bounds: Box2,
        horizontal: bool,
    ) -> Result<Self, String> {
        let range = match &encoding.scale {
            VisualizationScale::Linear { range, .. }
            | VisualizationScale::Log { range, .. }
            | VisualizationScale::Symlog { range, .. } => *range,
            _ => None,
        }
        .unwrap_or({
            if horizontal {
                [bounds.x, bounds.x + bounds.w]
            } else {
                [bounds.y + bounds.h, bounds.y]
            }
        });
        match &encoding.scale {
            VisualizationScale::Band | VisualizationScale::Point | VisualizationScale::Ordinal => {
                let mut categories = BTreeSet::new();
                for index in indices {
                    if let Some(value) = rows[*index].0.get(&encoding.field_id)
                        && let Some(category) = category_value(value)
                    {
                        categories.insert(category);
                    }
                }
                if categories.is_empty() {
                    return Err(format!(
                        "Categorical field '{}' has no non-null values.",
                        field.id
                    ));
                }
                Ok(Self::Categorical {
                    field_id: field.id.clone(),
                    domain: categories.into_iter().collect(),
                    range,
                })
            }
            VisualizationScale::Linear { domain, .. }
            | VisualizationScale::Log { domain, .. }
            | VisualizationScale::Symlog { domain, .. } => {
                Self::numeric(encoding, field, rows, indices, *domain, range)
            }
            VisualizationScale::Time | VisualizationScale::Identity => {
                Self::numeric(encoding, field, rows, indices, None, range)
            }
            unsupported => Err(format!(
                "Scale {unsupported:?} cannot position a Cartesian axis."
            )),
        }
    }

    fn numeric_range(
        encoding: &VisualizationEncoding,
        field: &VisualizationField,
        rows: &[VisualizationRecord],
        indices: &[usize],
        range: [f64; 2],
    ) -> Result<Self, String> {
        let domain = match encoding.scale {
            VisualizationScale::Linear { domain, .. }
            | VisualizationScale::Log { domain, .. }
            | VisualizationScale::Symlog { domain, .. } => domain,
            _ => None,
        };
        Self::numeric(encoding, field, rows, indices, domain, range)
    }

    fn numeric(
        encoding: &VisualizationEncoding,
        field: &VisualizationField,
        rows: &[VisualizationRecord],
        indices: &[usize],
        specified_domain: Option<[f64; 2]>,
        range: [f64; 2],
    ) -> Result<Self, String> {
        let values: Vec<f64> = indices
            .iter()
            .filter_map(|index| rows[*index].0.get(&encoding.field_id))
            .filter_map(datum_number)
            .filter(|value| match encoding.scale {
                VisualizationScale::Log { .. } => *value > 0.0,
                _ => true,
            })
            .collect();
        let derived = if let (Some(min), Some(max)) = (
            values.iter().copied().min_by(f64::total_cmp),
            values.iter().copied().max_by(f64::total_cmp),
        ) {
            if min == max {
                let delta = if min == 0.0 { 1.0 } else { min.abs() * 0.05 };
                [min - delta, max + delta]
            } else {
                [min, max]
            }
        } else {
            return Err(format!(
                "Field '{}' has no usable numeric domain.",
                field.id
            ));
        };
        let domain = specified_domain.unwrap_or(derived);
        if !domain[0].is_finite() || !domain[1].is_finite() || domain[0] >= domain[1] {
            return Err(format!(
                "Field '{}' has an invalid numeric domain.",
                field.id
            ));
        }
        if matches!(encoding.scale, VisualizationScale::Log { .. }) && domain[0] <= 0.0 {
            return Err("Log scale domain must be strictly positive.".into());
        }
        if range.iter().any(|value| !value.is_finite()) || range[0] == range[1] {
            return Err("Scale output range must be finite and nonzero.".into());
        }
        Ok(Self::Numeric {
            field_id: field.id.clone(),
            scale: encoding.scale.clone(),
            domain,
            domain_explicit: specified_domain.is_some(),
            range,
        })
    }

    fn map_row(&self, row: &VisualizationRecord) -> Result<Option<f64>, String> {
        self.map_row_with_offset(row, 0.0)
    }

    fn map_row_with_offset(
        &self,
        row: &VisualizationRecord,
        offset: f64,
    ) -> Result<Option<f64>, String> {
        let field_id = match self {
            Self::Numeric { field_id, .. } | Self::Categorical { field_id, .. } => field_id,
        };
        let Some(value) = row.0.get(field_id) else {
            return Ok(None);
        };
        match self {
            Self::Numeric {
                scale,
                domain,
                range,
                ..
            } => {
                let Some(value) = datum_number(value) else {
                    return Ok(None);
                };
                let value = value + offset;
                if matches!(scale, VisualizationScale::Identity) {
                    return Ok(Some(value));
                }
                let (value, d0, d1) = match scale {
                    VisualizationScale::Log { .. } => {
                        if value <= 0.0 {
                            return Ok(None);
                        }
                        (value.ln(), domain[0].ln(), domain[1].ln())
                    }
                    VisualizationScale::Symlog { constant, .. } => (
                        symlog(value, *constant),
                        symlog(domain[0], *constant),
                        symlog(domain[1], *constant),
                    ),
                    _ => (value, domain[0], domain[1]),
                };
                Ok(Some(
                    range[0] + ((value - d0) / (d1 - d0)) * (range[1] - range[0]),
                ))
            }
            Self::Categorical { domain, range, .. } => {
                let Some(category) = category_value(value) else {
                    return Ok(None);
                };
                let Some(index) = domain.iter().position(|item| item == &category) else {
                    return Ok(None);
                };
                let step = (range[1] - range[0]) / domain.len() as f64;
                Ok(Some(range[0] + (index as f64 + 0.5) * step))
            }
        }
    }

    fn map_number(&self, value: f64) -> Result<f64, String> {
        let Self::Numeric {
            scale,
            domain,
            range,
            ..
        } = self
        else {
            return Err("A categorical axis cannot map a numeric baseline.".into());
        };
        if matches!(scale, VisualizationScale::Identity) {
            return Ok(value);
        }
        let (value, d0, d1) = match scale {
            VisualizationScale::Log { .. } => {
                if value <= 0.0 {
                    return Err("Log scale cannot map a non-positive baseline.".into());
                }
                (value.ln(), domain[0].ln(), domain[1].ln())
            }
            VisualizationScale::Symlog { constant, .. } => (
                symlog(value, *constant),
                symlog(domain[0], *constant),
                symlog(domain[1], *constant),
            ),
            _ => (value, domain[0], domain[1]),
        };
        Ok(range[0] + ((value - d0) / (d1 - d0)) * (range[1] - range[0]))
    }

    fn is_categorical(&self) -> bool {
        matches!(self, Self::Categorical { .. })
    }

    fn include_zero_baseline(&mut self) -> Result<(), String> {
        let Self::Numeric {
            scale,
            domain,
            domain_explicit,
            ..
        } = self
        else {
            return Err("A categorical scale cannot use a numeric zero baseline.".into());
        };
        if matches!(scale, VisualizationScale::Log { .. }) {
            return Err("A zero baseline is not valid on a logarithmic scale.".into());
        }
        if *domain_explicit && (domain[0] > 0.0 || domain[1] < 0.0) {
            return Err("An explicit bar scale domain must include zero.".into());
        }
        domain[0] = domain[0].min(0.0);
        domain[1] = domain[1].max(0.0);
        if domain[0] == domain[1] {
            domain[1] = 1.0;
        }
        Ok(())
    }

    fn band_width(&self) -> Option<f64> {
        match self {
            Self::Categorical { domain, range, .. } => {
                Some((range[1] - range[0]).abs() / domain.len() as f64)
            }
            _ => None,
        }
    }

    fn axis(
        &self,
        channel: VisualizationChannel,
        field: &VisualizationField,
    ) -> CompiledVisualizationAxis {
        let ticks = match self {
            Self::Categorical { domain, range, .. } => {
                let count = domain.len().min(6);
                let mut indices = Vec::with_capacity(count);
                if count == 1 {
                    indices.push(0);
                } else {
                    for slot in 0..count {
                        let index = slot * (domain.len() - 1) / (count - 1);
                        if indices.last() != Some(&index) {
                            indices.push(index);
                        }
                    }
                }
                let step = (range[1] - range[0]) / domain.len() as f64;
                indices
                    .into_iter()
                    .map(|index| CompiledVisualizationTick {
                        position: range[0] + (index as f64 + 0.5) * step,
                        label: truncate_tick_label(&domain[index]),
                    })
                    .collect()
            }
            Self::Numeric { scale, domain, .. } => (0..=4)
                .map(|index| {
                    let t = index as f64 / 4.0;
                    let value = match scale {
                        VisualizationScale::Log { .. } => {
                            (domain[0].ln() + t * (domain[1].ln() - domain[0].ln())).exp()
                        }
                        VisualizationScale::Symlog { constant, .. } => {
                            let a = symlog(domain[0], *constant);
                            let b = symlog(domain[1], *constant);
                            let transformed = a + t * (b - a);
                            transformed.signum() * constant * (transformed.abs().exp() - 1.0)
                        }
                        _ => domain[0] + t * (domain[1] - domain[0]),
                    };
                    CompiledVisualizationTick {
                        position: self.map_number(value).unwrap_or(0.0),
                        label: format_tick(value),
                    }
                })
                .collect(),
        };
        CompiledVisualizationAxis {
            channel,
            field_id: field.id.clone(),
            unit: field.unit.clone(),
            ticks,
        }
    }
}

fn format_tick(value: f64) -> String {
    let abs = value.abs();
    if value != 0.0 && !(0.001..100_000.0).contains(&abs) {
        format!("{value:.2e}")
    } else {
        format!("{value:.3}")
            .trim_end_matches('0')
            .trim_end_matches('.')
            .to_owned()
    }
}

fn truncate_tick_label(value: &str) -> String {
    if value.len() <= MAX_TICK_LABEL_BYTES {
        return value.to_owned();
    }
    let mut end = MAX_TICK_LABEL_BYTES;
    while !value.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &value[..end])
}

struct RectCompileContext<'a> {
    layer: &'a VisualizationLayer,
    layer_index: usize,
    channels: &'a BTreeMap<VisualizationChannel, &'a VisualizationEncoding>,
    fields: &'a BTreeMap<&'a str, &'a VisualizationField>,
    rows: &'a [VisualizationRecord],
    indices: &'a [usize],
    points: &'a [(usize, [f64; 2])],
    x_map: &'a AxisMap,
    y_map: &'a AxisMap,
    stack_baselines: &'a BTreeMap<usize, f64>,
    bounds: Box2,
}

fn compile_rect_marks(
    output: &mut Vec<CompiledVisualizationMark>,
    context: RectCompileContext<'_>,
) -> Result<(), String> {
    let RectCompileContext {
        layer,
        layer_index,
        channels,
        fields,
        rows,
        indices,
        points,
        x_map,
        y_map,
        stack_baselines,
        bounds,
    } = context;
    if channels.contains_key(&VisualizationChannel::X2)
        && channels.contains_key(&VisualizationChannel::Y2)
    {
        let x2 = channels[&VisualizationChannel::X2];
        let y2 = channels[&VisualizationChannel::Y2];
        let x2_map = AxisMap::build(
            x2,
            fields[x2.field_id.as_str()],
            rows,
            indices,
            bounds,
            true,
        )?;
        let y2_map = AxisMap::build(
            y2,
            fields[y2.field_id.as_str()],
            rows,
            indices,
            bounds,
            false,
        )?;
        for (index, first) in points {
            let Some(x2) = x2_map.map_row(&rows[*index])? else {
                continue;
            };
            let Some(y2) = y2_map.map_row(&rows[*index])? else {
                continue;
            };
            push_mark(
                output,
                layer,
                layer_index,
                VisualizationPrimitive::Rect {
                    bounds: Box2 {
                        x: first[0].min(x2),
                        y: first[1].min(y2),
                        w: (x2 - first[0]).abs(),
                        h: (y2 - first[1]).abs(),
                    },
                },
            )?;
        }
    } else if x_map.is_categorical() {
        let width = x_map.band_width().unwrap_or(0.0) * 0.8;
        let zero = y_map.map_number(0.0)?;
        for (row_index, point) in points {
            let start = stack_baselines.get(row_index).copied().unwrap_or(0.0);
            let start = y_map.map_number(start)?;
            push_mark(
                output,
                layer,
                layer_index,
                VisualizationPrimitive::Rect {
                    bounds: Box2 {
                        x: point[0] - width / 2.0,
                        y: point[1].min(if stack_baselines.contains_key(row_index) {
                            start
                        } else {
                            zero
                        }),
                        w: width,
                        h: (if stack_baselines.contains_key(row_index) {
                            start
                        } else {
                            zero
                        } - point[1])
                            .abs(),
                    },
                },
            )?;
        }
    } else if y_map.is_categorical() {
        let height = y_map.band_width().unwrap_or(0.0) * 0.8;
        let zero = x_map.map_number(0.0)?;
        for (_, point) in points {
            push_mark(
                output,
                layer,
                layer_index,
                VisualizationPrimitive::Rect {
                    bounds: Box2 {
                        x: point[0].min(zero),
                        y: point[1] - height / 2.0,
                        w: (zero - point[0]).abs(),
                        h: height,
                    },
                },
            )?;
        }
    } else {
        return Err(format!(
            "Rect layer '{}' needs a categorical axis for baseline bars or paired X2/Y2 extents.",
            layer.id
        ));
    }
    Ok(())
}

fn apply_supported_transforms(
    indices: &mut Vec<usize>,
    rows: &mut [VisualizationRecord],
    transforms: &[VisualizationTransform],
    x_field_id: &str,
    y_field_id: &str,
    mark: VisualizationMark,
) -> Result<BTreeMap<usize, f64>, String> {
    let mut stack_baselines = BTreeMap::new();
    for transform in transforms {
        match transform {
            VisualizationTransform::FilterNulls { field_id } => {
                indices.retain(|index| {
                    rows[*index]
                        .0
                        .get(field_id)
                        .is_some_and(|value| *value != VisualizationDatum::Null)
                });
            }
            VisualizationTransform::Sort {
                field_id,
                descending,
            } => {
                indices.sort_by(|a, b| {
                    let order = compare_datum(rows[*a].0.get(field_id), rows[*b].0.get(field_id));
                    if *descending { order.reverse() } else { order }
                });
            }
            VisualizationTransform::Sample { limit, seed } => {
                indices.sort_by_key(|index| seeded_key(*seed, *index as u64));
                indices.truncate(*limit as usize);
                indices.sort_unstable();
            }
            VisualizationTransform::Jitter { .. } => {}
            VisualizationTransform::Aggregate {
                field_id,
                operation,
            } => {
                if field_id != y_field_id {
                    return Err(format!(
                        "Aggregate target '{field_id}' must match Y field '{y_field_id}'."
                    ));
                }
                let groups = group_indices_by_value(indices, rows, x_field_id);
                let mut grouped_indices = Vec::with_capacity(groups.len());
                for group in groups.values() {
                    let Some(first) = group.first().copied() else {
                        continue;
                    };
                    let values: Vec<f64> = group
                        .iter()
                        .filter_map(|index| rows[*index].0.get(field_id).and_then(datum_number))
                        .collect();
                    let aggregate = aggregate_values(&values, *operation)?;
                    rows[first].0.insert(
                        field_id.clone(),
                        aggregate
                            .map(VisualizationDatum::Number)
                            .unwrap_or(VisualizationDatum::Null),
                    );
                    grouped_indices.push(first);
                }
                *indices = grouped_indices;
            }
            VisualizationTransform::Bin { field_id, bins } => {
                let values: Vec<f64> = indices
                    .iter()
                    .filter_map(|index| rows[*index].0.get(field_id).and_then(datum_number))
                    .collect();
                let Some(minimum) = values.iter().copied().reduce(f64::min) else {
                    continue;
                };
                let maximum = values.iter().copied().reduce(f64::max).unwrap_or(minimum);
                if maximum == minimum {
                    continue;
                }
                let bin_width = (maximum - minimum) / f64::from(*bins);
                for index in indices.iter().copied() {
                    let Some(value) = rows[index].0.get(field_id).and_then(datum_number) else {
                        continue;
                    };
                    let bin = (((value - minimum) / bin_width).floor() as usize)
                        .min(usize::from(*bins) - 1);
                    let center = minimum + (bin as f64 + 0.5) * bin_width;
                    if !finite_bounded(center) {
                        return Err(format!(
                            "Bin transform on '{field_id}' produced an out-of-bounds center."
                        ));
                    }
                    rows[index]
                        .0
                        .insert(field_id.clone(), VisualizationDatum::Number(center));
                }
            }
            VisualizationTransform::Stack {
                field_id,
                normalize,
            } => {
                if mark != VisualizationMark::Rect
                    || field_id != y_field_id
                    || indices.iter().any(|index| {
                        matches!(
                            rows[*index].0.get(y_field_id),
                            Some(VisualizationDatum::Number(value)) if *normalize && *value < 0.0
                        )
                    })
                {
                    return Err(format!(
                        "Stack transform on '{field_id}' requires a rect Y field and non-negative values when normalized."
                    ));
                }
                let groups = group_indices_by_value(indices, rows, x_field_id);
                for group in groups.values() {
                    let positive_total = group
                        .iter()
                        .filter_map(|index| rows[*index].0.get(field_id).and_then(datum_number))
                        .filter(|value| *value > 0.0)
                        .sum::<f64>();
                    let negative_total = group
                        .iter()
                        .filter_map(|index| rows[*index].0.get(field_id).and_then(datum_number))
                        .filter(|value| *value < 0.0)
                        .map(f64::abs)
                        .sum::<f64>();
                    let (mut positive, mut negative) = (0.0, 0.0);
                    for index in group {
                        let Some(value) = rows[*index].0.get(field_id).and_then(datum_number)
                        else {
                            continue;
                        };
                        let baseline = if value >= 0.0 { positive } else { negative };
                        let end = if value >= 0.0 {
                            positive += value;
                            positive
                        } else {
                            negative += value;
                            negative
                        };
                        let (baseline, end) = if *normalize {
                            if value >= 0.0 {
                                if positive_total == 0.0 {
                                    (0.0, 0.0)
                                } else {
                                    (baseline / positive_total, end / positive_total)
                                }
                            } else if negative_total == 0.0 {
                                (0.0, 0.0)
                            } else {
                                (baseline / negative_total.abs(), end / negative_total.abs())
                            }
                        } else {
                            (baseline, end)
                        };
                        if !finite_bounded(baseline) || !finite_bounded(end) {
                            return Err(format!(
                                "Stack transform on '{field_id}' produced an out-of-bounds extent."
                            ));
                        }
                        stack_baselines.insert(*index, baseline);
                        rows[*index]
                            .0
                            .insert(field_id.clone(), VisualizationDatum::Number(end));
                    }
                }
            }
        }
    }
    Ok(stack_baselines)
}

fn group_indices_by_value(
    indices: &[usize],
    rows: &[VisualizationRecord],
    field_id: &str,
) -> BTreeMap<String, Vec<usize>> {
    let mut groups = BTreeMap::new();
    for index in indices {
        let key = rows[*index]
            .0
            .get(field_id)
            .map(datum_group_key)
            .unwrap_or_else(|| "missing".into());
        groups.entry(key).or_insert_with(Vec::new).push(*index);
    }
    groups
}

fn datum_group_key(value: &VisualizationDatum) -> String {
    match value {
        VisualizationDatum::Number(value) => format!("n:{:016x}", value.to_bits()),
        VisualizationDatum::Text(value) => format!("s:{}:{value}", value.len()),
        VisualizationDatum::Boolean(value) => format!("b:{value}"),
        VisualizationDatum::Geometry(points) => format!("g:{}", points.len()),
        VisualizationDatum::Null => "null".into(),
    }
}

fn aggregate_values(values: &[f64], operation: AggregateOperation) -> Result<Option<f64>, String> {
    let result = match operation {
        AggregateOperation::Count => Some(values.len() as f64),
        AggregateOperation::Sum => (!values.is_empty()).then(|| values.iter().sum()),
        AggregateOperation::Mean => {
            (!values.is_empty()).then(|| values.iter().sum::<f64>() / values.len() as f64)
        }
        AggregateOperation::Min => values.iter().copied().reduce(f64::min),
        AggregateOperation::Max => values.iter().copied().reduce(f64::max),
        AggregateOperation::Median => {
            if values.is_empty() {
                None
            } else {
                let mut ordered = values.to_vec();
                ordered.sort_by(f64::total_cmp);
                let middle = ordered.len() / 2;
                Some(if ordered.len().is_multiple_of(2) {
                    ordered[middle - 1] / 2.0 + ordered[middle] / 2.0
                } else {
                    ordered[middle]
                })
            }
        }
    };
    if result.is_some_and(|value| !finite_bounded(value)) {
        return Err("Aggregate transform produced an out-of-bounds result.".into());
    }
    Ok(result)
}

fn push_mark(
    output: &mut Vec<CompiledVisualizationMark>,
    layer: &VisualizationLayer,
    layer_index: usize,
    primitive: VisualizationPrimitive,
) -> Result<(), String> {
    if output.len() >= MAX_VISUALIZATION_OUTPUT_MARKS {
        return Err(format!(
            "Visualization output exceeds the {MAX_VISUALIZATION_OUTPUT_MARKS}-mark limit."
        ));
    }
    output.push(CompiledVisualizationMark {
        layer_id: layer.id.clone(),
        layer_index,
        primitive,
    });
    Ok(())
}

fn datum_matches_field(datum: &VisualizationDatum, value_type: VisualizationValueType) -> bool {
    matches!(datum, VisualizationDatum::Null)
        || matches!(
            (datum, value_type),
            (VisualizationDatum::Number(value), VisualizationValueType::Quantitative) if finite_bounded(*value)
        )
        || matches!(
            (datum, value_type),
            (VisualizationDatum::Number(value), VisualizationValueType::Temporal | VisualizationValueType::Longitude | VisualizationValueType::Latitude) if finite_bounded(*value)
        )
        || matches!((datum, value_type), (VisualizationDatum::Geometry(vertices), VisualizationValueType::GeographicGeometry) if (3..=65_536).contains(&vertices.len()) && vertices.iter().flatten().all(|value| value.is_finite() && value.abs() <= 1_000_000.0))
        || matches!(
            (datum, value_type),
            (
                VisualizationDatum::Text(_),
                VisualizationValueType::Categorical
                    | VisualizationValueType::Ordinal
                    | VisualizationValueType::Text
            )
        )
        || matches!(
            (datum, value_type),
            (
                VisualizationDatum::Boolean(_),
                VisualizationValueType::Boolean
                    | VisualizationValueType::Categorical
                    | VisualizationValueType::Ordinal
            )
        )
}

fn datum_number(value: &VisualizationDatum) -> Option<f64> {
    match value {
        VisualizationDatum::Number(value) if value.is_finite() => Some(*value),
        _ => None,
    }
}

fn category_value(value: &VisualizationDatum) -> Option<String> {
    match value {
        VisualizationDatum::Text(value) => Some(value.clone()),
        VisualizationDatum::Boolean(value) => Some(value.to_string()),
        _ => None,
    }
}

fn compare_datum(
    a: Option<&VisualizationDatum>,
    b: Option<&VisualizationDatum>,
) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (a, b) {
        (None, None) | (Some(VisualizationDatum::Null), Some(VisualizationDatum::Null)) => {
            Ordering::Equal
        }
        (None, Some(_)) | (Some(VisualizationDatum::Null), Some(_)) => Ordering::Greater,
        (Some(_), None) | (Some(_), Some(VisualizationDatum::Null)) => Ordering::Less,
        (Some(VisualizationDatum::Number(a)), Some(VisualizationDatum::Number(b))) => {
            a.total_cmp(b)
        }
        (Some(VisualizationDatum::Text(a)), Some(VisualizationDatum::Text(b))) => a.cmp(b),
        (Some(VisualizationDatum::Boolean(a)), Some(VisualizationDatum::Boolean(b))) => a.cmp(b),
        (Some(VisualizationDatum::Geometry(a)), Some(VisualizationDatum::Geometry(b))) => {
            a.len().cmp(&b.len())
        }
        (Some(a), Some(b)) => format!("{a:?}").cmp(&format!("{b:?}")),
    }
}

fn seeded_key(seed: u64, value: u64) -> u64 {
    let mut x = value.wrapping_add(seed).wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^ (x >> 31)
}

fn jitter_offset(transforms: &[VisualizationTransform], field_id: &str, row: usize) -> f64 {
    transforms
        .iter()
        .find_map(|transform| match transform {
            VisualizationTransform::Jitter {
                field_id: target,
                seed,
                amplitude,
            } if target == field_id => {
                let unit = (seeded_key(*seed, row as u64) >> 11) as f64 / (1u64 << 53) as f64;
                Some((unit - 0.5) * amplitude)
            }
            _ => None,
        })
        .unwrap_or(0.0)
}

fn symlog(value: f64, constant: f64) -> f64 {
    value.signum() * (1.0 + value.abs() / constant).ln()
}

fn validate_id(label: &str, value: &str) -> Result<(), String> {
    if value.is_empty()
        || value.len() > MAX_ID_BYTES
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b':'))
    {
        Err(format!(
            "Visualization {label} is empty or has invalid characters."
        ))
    } else {
        Ok(())
    }
}

fn validate_encoding(
    encoding: &VisualizationEncoding,
    field: &VisualizationField,
) -> Result<(), String> {
    let type_ok = match encoding.channel {
        VisualizationChannel::X
        | VisualizationChannel::Y
        | VisualizationChannel::X2
        | VisualizationChannel::Y2 => matches!(
            field.value_type,
            VisualizationValueType::Quantitative
                | VisualizationValueType::Temporal
                | VisualizationValueType::Categorical
                | VisualizationValueType::Ordinal
        ),
        VisualizationChannel::Size | VisualizationChannel::Angle | VisualizationChannel::Radius => {
            field.value_type == VisualizationValueType::Quantitative
        }
        VisualizationChannel::Order => matches!(
            field.value_type,
            VisualizationValueType::Quantitative
                | VisualizationValueType::Temporal
                | VisualizationValueType::Categorical
                | VisualizationValueType::Ordinal
        ),
        VisualizationChannel::Longitude => field.value_type == VisualizationValueType::Longitude,
        VisualizationChannel::Latitude => field.value_type == VisualizationValueType::Latitude,
        VisualizationChannel::Geometry => {
            field.value_type == VisualizationValueType::GeographicGeometry
        }
        VisualizationChannel::Color => true,
        VisualizationChannel::Shape
        | VisualizationChannel::Text
        | VisualizationChannel::Detail
        | VisualizationChannel::Row
        | VisualizationChannel::Column => true,
    };
    if !type_ok {
        return Err(format!(
            "Field '{}' of type {:?} cannot bind to channel {:?}.",
            field.id, field.value_type, encoding.channel
        ));
    }
    let numeric_scale = match &encoding.scale {
        VisualizationScale::Linear { domain, range } => {
            validate_domain(*domain)?;
            validate_range(*range)?;
            matches!(
                field.value_type,
                VisualizationValueType::Quantitative
                    | VisualizationValueType::Longitude
                    | VisualizationValueType::Latitude
            )
        }
        VisualizationScale::Log { domain, range } => {
            validate_domain(*domain)?;
            validate_range(*range)?;
            if domain.is_some_and(|d| d[0] <= 0.0) {
                return Err("Log scale domain must be strictly positive.".into());
            }
            field.value_type == VisualizationValueType::Quantitative
        }
        VisualizationScale::Symlog {
            constant,
            domain,
            range,
        } => {
            validate_domain(*domain)?;
            validate_range(*range)?;
            finite_bounded(*constant)
                && *constant > 0.0
                && field.value_type == VisualizationValueType::Quantitative
        }
        VisualizationScale::Time => field.value_type == VisualizationValueType::Temporal,
        VisualizationScale::Band | VisualizationScale::Point | VisualizationScale::Ordinal => {
            matches!(
                field.value_type,
                VisualizationValueType::Categorical | VisualizationValueType::Ordinal
            )
        }
        VisualizationScale::SequentialColor => {
            field.value_type == VisualizationValueType::Quantitative
        }
        VisualizationScale::DivergingColor { center } => {
            finite_bounded(*center) && field.value_type == VisualizationValueType::Quantitative
        }
        VisualizationScale::Identity => matches!(
            field.value_type,
            VisualizationValueType::Quantitative
                | VisualizationValueType::Temporal
                | VisualizationValueType::Longitude
                | VisualizationValueType::Latitude
        ),
    };
    if !numeric_scale {
        return Err(format!(
            "Scale {:?} is incompatible with field '{}' of type {:?}.",
            encoding.scale, field.id, field.value_type
        ));
    }
    Ok(())
}

fn validate_domain(domain: Option<[f64; 2]>) -> Result<(), String> {
    if let Some([a, b]) = domain
        && (!finite_bounded(a) || !finite_bounded(b) || a >= b)
    {
        return Err("Visualization scale domain must be finite, bounded and ascending.".into());
    }
    Ok(())
}

fn validate_range(range: Option<[f64; 2]>) -> Result<(), String> {
    if let Some([a, b]) = range
        && (!finite_bounded(a) || !finite_bounded(b) || a == b)
    {
        return Err("Visualization scale range must be finite, bounded and nonzero.".into());
    }
    Ok(())
}

fn finite_bounded(value: f64) -> bool {
    value.is_finite() && value.abs() <= MAX_NUMERIC_DOMAIN
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> VisualizationSpec {
        VisualizationSpec {
            schema_version: VISUALIZATION_SPEC_VERSION,
            id: "sales-line".into(),
            archetype_id: "viz.temporal.line".into(),
            source: VisualizationDataSource {
                source_id: "sales.daily".into(),
                fields: vec![
                    VisualizationField {
                        id: "day".into(),
                        value_type: VisualizationValueType::Temporal,
                        unit: Some("date".into()),
                    },
                    VisualizationField {
                        id: "revenue".into(),
                        value_type: VisualizationValueType::Quantitative,
                        unit: Some("USD".into()),
                    },
                ],
                max_rows: 100_000,
            },
            coordinates: VisualizationCoordinates::Cartesian,
            layers: vec![VisualizationLayer {
                id: "series".into(),
                mark: VisualizationMark::Line,
                encodings: vec![
                    VisualizationEncoding {
                        channel: VisualizationChannel::X,
                        field_id: "day".into(),
                        scale: VisualizationScale::Time,
                    },
                    VisualizationEncoding {
                        channel: VisualizationChannel::Y,
                        field_id: "revenue".into(),
                        scale: VisualizationScale::Linear {
                            domain: Some([0.0, 100_000.0]),
                            range: Some([1.0, 0.0]),
                        },
                    },
                ],
                transforms: vec![VisualizationTransform::FilterNulls {
                    field_id: "revenue".into(),
                }],
            }],
            interactions: vec![
                VisualizationInteraction::Tooltip,
                VisualizationInteraction::KeyboardNavigation,
            ],
            missing_data: MissingDataPolicy::SkipRow,
            accessibility: VisualizationAccessibility {
                summary: "Daily revenue over time".into(),
                data_table_fields: vec!["day".into(), "revenue".into()],
            },
            provenance: VisualizationProvenance {
                description: "Application sales data".into(),
                source_refs: vec!["application.dataflow.sales_daily".into()],
            },
        }
    }

    #[test]
    fn validates_and_round_trips_a_typed_layered_spec() {
        let spec = fixture();
        spec.validate().unwrap();
        let encoded = serde_json::to_string(&spec).unwrap();
        let decoded: VisualizationSpec = serde_json::from_str(&encoded).unwrap();
        assert_eq!(decoded, spec);
        decoded.validate().unwrap();
    }

    #[test]
    fn rejects_unknown_fields_and_invalid_bindings() {
        let mut spec = fixture();
        spec.layers[0].encodings[1].field_id = "missing".into();
        assert!(spec.validate().unwrap_err().contains("unknown field"));

        let mut spec = fixture();
        spec.layers[0].encodings[0].scale = VisualizationScale::Log {
            domain: Some([0.0, 10.0]),
            range: None,
        };
        assert!(spec.validate().unwrap_err().contains("strictly positive"));

        let json = serde_json::to_string(&fixture()).unwrap();
        let future = json.trim_end_matches('}').to_owned() + ",\"unmodeled\":true}";
        assert!(serde_json::from_str::<VisualizationSpec>(&future).is_err());
    }

    #[test]
    fn rejects_duplicate_channels_and_unbounded_transform_work() {
        let mut spec = fixture();
        let duplicate = spec.layers[0].encodings[0].clone();
        spec.layers[0].encodings.push(duplicate);
        assert!(spec.validate().unwrap_err().contains("more than once"));

        let mut spec = fixture();
        spec.layers[0].transforms = (0..=MAX_VISUALIZATION_TRANSFORMS)
            .map(|_| VisualizationTransform::Sample { limit: 1, seed: 7 })
            .collect();
        assert!(spec.validate().unwrap_err().contains("transform limit"));
    }

    #[test]
    fn enforces_coordinate_and_scale_data_types() {
        let mut spec = fixture();
        spec.layers[0].encodings[0].scale = VisualizationScale::Linear {
            domain: None,
            range: None,
        };
        assert!(spec.validate().unwrap_err().contains("incompatible"));

        let mut spec = fixture();
        spec.coordinates = VisualizationCoordinates::Geographic {
            projection: GeographicProjection::EqualEarth,
        };
        assert!(spec.validate().unwrap_err().contains("longitude/latitude"));
    }

    #[test]
    fn compiles_bounded_cartesian_line_geometry_deterministically() {
        let mut spec = fixture();
        spec.layers[0].transforms.clear();
        spec.layers[0].encodings[1].scale = VisualizationScale::Linear {
            domain: Some([0.0, 100.0]),
            range: None,
        };
        let rows = vec![record(0.0, 10.0), record(1.0, 50.0), record(2.0, 90.0)];
        let bounds = Box2 {
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
        };
        let first = spec.compile_cartesian(&rows, bounds).unwrap();
        let second = spec.compile_cartesian(&rows, bounds).unwrap();
        assert_eq!(first, second);
        assert_eq!(first.marks.len(), 1);
        assert_eq!(
            first.marks[0].primitive,
            VisualizationPrimitive::Polyline {
                points: vec![[0.0, 90.0], [50.0, 50.0], [100.0, 10.0]],
            }
        );
    }

    #[test]
    fn compiles_category_bars_and_rejects_unsupported_semantics() {
        let mut spec = fixture();
        spec.source.fields[0].value_type = VisualizationValueType::Categorical;
        spec.layers[0].mark = VisualizationMark::Rect;
        spec.layers[0].encodings = vec![
            VisualizationEncoding {
                channel: VisualizationChannel::X,
                field_id: "day".into(),
                scale: VisualizationScale::Band,
            },
            VisualizationEncoding {
                channel: VisualizationChannel::Y,
                field_id: "revenue".into(),
                scale: VisualizationScale::Linear {
                    domain: Some([0.0, 100.0]),
                    range: None,
                },
            },
        ];
        spec.layers[0].transforms.clear();
        let rows = vec![category_record("A", 25.0), category_record("B", 75.0)];
        let result = spec
            .compile_cartesian(
                &rows,
                Box2 {
                    x: 0.0,
                    y: 0.0,
                    w: 100.0,
                    h: 100.0,
                },
            )
            .unwrap();
        assert_eq!(result.marks.len(), 2);
        assert!(result.marks.iter().all(|mark| matches!(
            mark.primitive,
            VisualizationPrimitive::Rect { bounds } if bounds.w > 0.0 && bounds.h > 0.0
        )));

        spec.layers[0].encodings.push(VisualizationEncoding {
            channel: VisualizationChannel::Color,
            field_id: "revenue".into(),
            scale: VisualizationScale::SequentialColor,
        });
        assert!(
            spec.compile_cartesian(
                &rows,
                Box2 {
                    x: 0.0,
                    y: 0.0,
                    w: 100.0,
                    h: 100.0,
                }
            )
            .unwrap_err()
            .contains("no geometry compiler")
        );
    }

    #[test]
    fn applies_grouped_aggregation_and_numeric_binning() {
        let mut spec = fixture();
        spec.layers[0].encodings[1].scale = VisualizationScale::Linear {
            domain: Some([0.0, 100.0]),
            range: None,
        };
        spec.layers[0].transforms = vec![VisualizationTransform::Aggregate {
            field_id: "revenue".into(),
            operation: AggregateOperation::Mean,
        }];
        let rows = vec![record(0.0, 10.0), record(0.0, 30.0), record(1.0, 40.0)];
        let result = spec
            .compile_cartesian(
                &rows,
                Box2 {
                    x: 0.0,
                    y: 0.0,
                    w: 100.0,
                    h: 100.0,
                },
            )
            .unwrap();
        assert_eq!(result.marks.len(), 1);
        assert_eq!(
            result.marks[0].primitive,
            VisualizationPrimitive::Polyline {
                points: vec![[0.0, 80.0], [100.0, 60.0]],
            }
        );

        spec.layers[0].transforms = vec![VisualizationTransform::Bin {
            field_id: "day".into(),
            bins: 2,
        }];
        spec.source.fields[0].value_type = VisualizationValueType::Quantitative;
        spec.layers[0].encodings[0].scale = VisualizationScale::Linear {
            domain: None,
            range: None,
        };
        let binned = spec.compile_cartesian(&rows, result.bounds).unwrap();
        let VisualizationPrimitive::Polyline { points } = &binned.marks[0].primitive else {
            panic!("expected a line geometry")
        };
        assert_eq!(
            points.iter().map(|point| point[0]).collect::<Vec<_>>(),
            [0.0, 0.0, 100.0]
        );
    }

    #[test]
    fn aggregate_ignores_null_values_and_rejects_out_of_range_sums() {
        let mut spec = fixture();
        spec.layers[0].encodings[1].scale = VisualizationScale::Linear {
            domain: Some([0.0, 100.0]),
            range: None,
        };
        spec.layers[0].transforms = vec![VisualizationTransform::Aggregate {
            field_id: "revenue".into(),
            operation: AggregateOperation::Mean,
        }];
        let mut null_revenue = record(0.0, 0.0);
        null_revenue
            .0
            .insert("revenue".into(), VisualizationDatum::Null);
        let rows = vec![null_revenue, record(0.0, 30.0), record(1.0, 40.0)];
        let result = spec
            .compile_cartesian(
                &rows,
                Box2 {
                    x: 0.0,
                    y: 0.0,
                    w: 100.0,
                    h: 100.0,
                },
            )
            .unwrap();
        assert_eq!(result.marks.len(), 1);
        assert_eq!(
            result.marks[0].primitive,
            VisualizationPrimitive::Polyline {
                points: vec![[0.0, 70.0], [100.0, 60.0]],
            }
        );

        spec.layers[0].transforms = vec![VisualizationTransform::Aggregate {
            field_id: "revenue".into(),
            operation: AggregateOperation::Sum,
        }];
        spec.layers[0].encodings[1].scale = VisualizationScale::Linear {
            domain: Some([0.0, MAX_NUMERIC_DOMAIN]),
            range: None,
        };
        let rows = vec![record(0.0, MAX_NUMERIC_DOMAIN); 2];
        assert!(
            spec.compile_cartesian(
                &rows,
                Box2 {
                    x: 0.0,
                    y: 0.0,
                    w: 100.0,
                    h: 100.0,
                },
            )
            .unwrap_err()
            .contains("Aggregate transform produced an out-of-bounds result")
        );
    }

    #[test]
    fn stacks_rect_marks_as_bounded_categorical_segments() {
        let mut spec = fixture();
        spec.source.fields[0].value_type = VisualizationValueType::Categorical;
        spec.layers[0].mark = VisualizationMark::Rect;
        spec.layers[0].encodings = vec![
            VisualizationEncoding {
                channel: VisualizationChannel::X,
                field_id: "day".into(),
                scale: VisualizationScale::Band,
            },
            VisualizationEncoding {
                channel: VisualizationChannel::Y,
                field_id: "revenue".into(),
                scale: VisualizationScale::Linear {
                    domain: Some([0.0, 5.0]),
                    range: None,
                },
            },
        ];
        spec.layers[0].transforms = vec![VisualizationTransform::Stack {
            field_id: "revenue".into(),
            normalize: false,
        }];
        let rows = vec![
            category_record("A", 2.0),
            category_record("A", 3.0),
            category_record("B", 4.0),
            category_record("B", 1.0),
        ];
        let result = spec
            .compile_cartesian(
                &rows,
                Box2 {
                    x: 0.0,
                    y: 0.0,
                    w: 100.0,
                    h: 100.0,
                },
            )
            .unwrap();
        assert_eq!(result.marks.len(), 4);
        let heights: Vec<_> = result
            .marks
            .iter()
            .map(|mark| match mark.primitive {
                VisualizationPrimitive::Rect { bounds } => bounds.h,
                _ => panic!("expected a stacked rectangle"),
            })
            .collect();
        assert_eq!(heights, [40.0, 60.0, 80.0, 20.0]);

        spec.layers[0].transforms = vec![VisualizationTransform::Stack {
            field_id: "revenue".into(),
            normalize: true,
        }];
        spec.layers[0].encodings[1].scale = VisualizationScale::Linear {
            domain: Some([0.0, 1.0]),
            range: None,
        };
        let rows = vec![
            category_record("A", 2.0),
            category_record("A", 3.0),
            category_record("B", 4.0),
            category_record("B", 1.0),
        ];
        let normalized = spec
            .compile_cartesian(
                &rows,
                Box2 {
                    x: 0.0,
                    y: 0.0,
                    w: 100.0,
                    h: 100.0,
                },
            )
            .unwrap();
        let normalized_heights: Vec<_> = normalized
            .marks
            .iter()
            .map(|mark| match mark.primitive {
                VisualizationPrimitive::Rect { bounds } => bounds.h,
                _ => panic!("expected a normalized stacked rectangle"),
            })
            .collect();
        assert_eq!(normalized_heights, [40.0, 60.0, 80.0, 20.0]);

        spec.layers[0].transforms = vec![VisualizationTransform::Stack {
            field_id: "revenue".into(),
            normalize: true,
        }];
        spec.layers[0].encodings[1].scale = VisualizationScale::Linear {
            domain: Some([-5.0, 5.0]),
            range: None,
        };
        let rows = vec![category_record("A", -1.0), category_record("A", 2.0)];
        assert!(
            spec.compile_cartesian(
                &rows,
                Box2 {
                    x: 0.0,
                    y: 0.0,
                    w: 100.0,
                    h: 100.0,
                },
            )
            .unwrap_err()
            .contains("non-negative values when normalized")
        );
    }

    #[test]
    fn rejects_misbound_or_misordered_stack_transforms() {
        let mut spec = fixture();
        spec.layers[0].transforms = vec![
            VisualizationTransform::Stack {
                field_id: "revenue".into(),
                normalize: false,
            },
            VisualizationTransform::Sort {
                field_id: "day".into(),
                descending: false,
            },
        ];
        assert!(spec.validate().unwrap_err().contains("final transform"));

        spec.layers[0].transforms = vec![VisualizationTransform::Bin {
            field_id: "revenue".into(),
            bins: 0,
        }];
        assert!(spec.validate().unwrap_err().contains("1..=4096"));
    }

    fn record(day: f64, revenue: f64) -> VisualizationRecord {
        VisualizationRecord(BTreeMap::from([
            ("day".into(), VisualizationDatum::Number(day)),
            ("revenue".into(), VisualizationDatum::Number(revenue)),
        ]))
    }

    fn category_record(day: &str, revenue: f64) -> VisualizationRecord {
        VisualizationRecord(BTreeMap::from([
            ("day".into(), VisualizationDatum::Text(day.into())),
            ("revenue".into(), VisualizationDatum::Number(revenue)),
        ]))
    }
}
