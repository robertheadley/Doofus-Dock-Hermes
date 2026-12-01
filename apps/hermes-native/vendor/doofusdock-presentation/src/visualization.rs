//! Toolkit-neutral declarative visualization grammar.
//!
//! Specs bind typed fields from an existing data source to shared marks,
//! coordinate systems, scales, transforms, interaction intents and accessible
//! alternatives. They do not own dataflow execution or paint pixels; adapters
//! resolve data and render the validated composition.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

pub const VISUALIZATION_SPEC_VERSION: u32 = 1;
pub const MAX_VISUALIZATION_FIELDS: usize = 256;
pub const MAX_VISUALIZATION_LAYERS: usize = 64;
pub const MAX_LAYER_ENCODINGS: usize = 16;
pub const MAX_VISUALIZATION_TRANSFORMS: usize = 32;
pub const MAX_VISUALIZATION_ROWS: u64 = 10_000_000;
const MAX_ID_BYTES: usize = 128;
const MAX_NUMERIC_DOMAIN: f64 = 1.0e12;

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
    pub accessibility: VisualizationAccessibility,
    pub provenance: VisualizationProvenance,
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
            for transform in &layer.transforms {
                let (field_id, quantitative) = match transform {
                    VisualizationTransform::FilterNulls { field_id }
                    | VisualizationTransform::Sort { field_id, .. } => (field_id, false),
                    VisualizationTransform::Aggregate {
                        field_id,
                        operation,
                    } => (field_id, !matches!(operation, AggregateOperation::Count)),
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
        VisualizationScale::Identity => true,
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
}
