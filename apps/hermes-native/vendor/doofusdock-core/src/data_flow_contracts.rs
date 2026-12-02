//! Optional port declarations that strengthen the existing Application IR data-flow graph.
//!
//! This sidecar does not define a second graph. It binds types and units to the source/output
//! and destination/input ports already named by `DataFlowEdgeSpec`.

use crate::{
    ApplicationIr, DataFlowEdgeSpec, NumericValueMappingSpec, StateValue, StateValueType,
    StreamClockDomain,
};
use doofus_ucm::SemanticUnit;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const DATA_FLOW_PORT_CONTRACTS_SCHEMA_VERSION: u32 = 1;
pub const DATA_FLOW_PORT_SIGNAL_CONTRACTS_SCHEMA_VERSION: u32 = 1;
pub const DATA_FLOW_PORT_CLOCK_CONTRACTS_SCHEMA_VERSION: u32 = 1;
pub const DATA_FLOW_NUMERIC_ADAPTERS_SCHEMA_VERSION: u32 = 1;
pub const DATA_FLOW_UNIT_CONVERSIONS_SCHEMA_VERSION: u32 = 1;
pub const DATA_FLOW_FLOAT_SERIES_ADAPTERS_SCHEMA_VERSION: u32 = 1;
pub const DATA_FLOW_INT_ADAPTERS_SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataFlowPortDirection {
    Input,
    Output,
}

/// Protocol family carried by a port, independent of its payload value type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataFlowSignalKind {
    /// Latest-value state or control value.
    State,
    /// Discrete occurrence; absence of an event is meaningful.
    Event,
    /// Ordered sampled values associated with a signal clock.
    Sampled,
    /// A bounded time/space frame such as an image, audio block, or telemetry frame.
    Frame,
}

/// Typed and unit-qualified declaration for one port on an existing graph node.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DataFlowPortContract {
    pub node_id: String,
    pub port_id: String,
    pub direction: DataFlowPortDirection,
    pub value_type: StateValueType,
    #[serde(default)]
    pub unit: SemanticUnit,
}

/// Optional signal-family declaration for one existing typed port.
///
/// Kept separate from `DataFlowPortContract` so existing public struct literals remain source
/// compatible while signal metadata evolves additively.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DataFlowPortSignalContract {
    pub node_id: String,
    pub port_id: String,
    pub direction: DataFlowPortDirection,
    pub signal_kind: DataFlowSignalKind,
}

/// Optional clock-family/rate binding for one timed port on the existing dataflow graph.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DataFlowPortClockContract {
    pub node_id: String,
    pub port_id: String,
    pub direction: DataFlowPortDirection,
    pub clock_domain: StreamClockDomain,
}

/// Explicit scalar range adapter attached to one existing float edge.
///
/// The adapter maps source values through normalized space using the same monotonic mapping
/// contract already used by numeric controls. It does not infer physical unit conversions.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DataFlowNumericAdapterSpec {
    pub edge_id: String,
    pub source_mapping: NumericValueMappingSpec,
    pub target_mapping: NumericValueMappingSpec,
}

/// Explicit physical conversion attached to one existing scalar Float edge.
///
/// This companion contract keeps the existing numeric adapter shape source-compatible and
/// prevents physical units from being inferred from range mappings.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataFlowUnitConversion {
    SecondsToMilliseconds,
    MillisecondsToSeconds,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DataFlowUnitConversionSpec {
    pub edge_id: String,
    pub conversion: DataFlowUnitConversion,
}

impl DataFlowUnitConversion {
    pub fn for_units(source: SemanticUnit, target: SemanticUnit) -> Option<Self> {
        match (source, target) {
            (SemanticUnit::Seconds, SemanticUnit::Milliseconds) => {
                Some(Self::SecondsToMilliseconds)
            }
            (SemanticUnit::Milliseconds, SemanticUnit::Seconds) => {
                Some(Self::MillisecondsToSeconds)
            }
            _ => None,
        }
    }

    pub fn units(self) -> (SemanticUnit, SemanticUnit) {
        match self {
            Self::SecondsToMilliseconds => (SemanticUnit::Seconds, SemanticUnit::Milliseconds),
            Self::MillisecondsToSeconds => (SemanticUnit::Milliseconds, SemanticUnit::Seconds),
        }
    }

    pub fn convert(self, value: f64) -> Result<f64, String> {
        if !value.is_finite() {
            return Err("Physical unit conversion requires a finite Float value.".into());
        }
        let converted = match self {
            Self::SecondsToMilliseconds => value * 1_000.0,
            Self::MillisecondsToSeconds => value / 1_000.0,
        };
        if !converted.is_finite() {
            return Err("Physical unit conversion produced a non-finite Float value.".into());
        }
        Ok(converted)
    }

    /// Apply this explicit unit conversion to one scalar or each ordered FloatSeries sample.
    pub fn adapt_value(self, value: &StateValue) -> Result<StateValue, String> {
        match value {
            StateValue::Float(value) => Ok(StateValue::Float(self.convert(*value)?)),
            StateValue::FloatSeries(samples) => {
                let converted = samples
                    .iter()
                    .map(|sample| {
                        let converted = self.convert(f64::from(*sample))? as f32;
                        if !converted.is_finite() {
                            return Err(
                                "FloatSeries unit conversion produced a non-finite Float sample."
                                    .into(),
                            );
                        }
                        Ok(converted)
                    })
                    .collect::<Result<Vec<_>, String>>()?;
                Ok(StateValue::FloatSeries(converted))
            }
            _ => Err("Physical unit conversions accept Float or FloatSeries values only.".into()),
        }
    }
}

impl DataFlowNumericAdapterSpec {
    pub fn adapt_value(&self, value: &StateValue) -> Result<StateValue, String> {
        let StateValue::Float(source_value) = value else {
            return Err("Numeric data-flow adapters accept scalar Float values only.".into());
        };
        let normalized = self.source_mapping.value_to_normalized(*source_value)?;
        let target_value = self.target_mapping.normalized_to_value(normalized)?;
        Ok(StateValue::Float(target_value))
    }
}

/// Explicit scalar mapping applied independently to every sample on one FloatSeries edge.
/// Sample order, count, and empty-series values are preserved; clock/time conversion is not.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DataFlowFloatSeriesAdapterSpec {
    pub edge_id: String,
    pub source_mapping: NumericValueMappingSpec,
    pub target_mapping: NumericValueMappingSpec,
}

impl DataFlowFloatSeriesAdapterSpec {
    pub fn adapt_value(&self, value: &StateValue) -> Result<StateValue, String> {
        let StateValue::FloatSeries(samples) = value else {
            return Err("FloatSeries adapters accept FloatSeries values only.".into());
        };
        let mapped = samples
            .iter()
            .map(|sample| {
                let normalized = self
                    .source_mapping
                    .value_to_normalized(f64::from(*sample))?;
                let mapped = self.target_mapping.normalized_to_value(normalized)? as f32;
                if !mapped.is_finite() {
                    return Err("FloatSeries adapter produced a non-finite Float sample.".into());
                }
                Ok(mapped)
            })
            .collect::<Result<Vec<_>, String>>()?;
        Ok(StateValue::FloatSeries(mapped))
    }
}

/// Exact integer affine mapping attached to one existing Int edge.
///
/// Uses checked i64 arithmetic to preserve values that cannot be represented exactly by f64.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DataFlowIntAdapterSpec {
    pub edge_id: String,
    pub scale: i64,
    pub offset: i64,
}

impl DataFlowIntAdapterSpec {
    pub fn adapt_value(&self, value: &StateValue) -> Result<StateValue, String> {
        let StateValue::Int(source) = value else {
            return Err("Integer data-flow adapters accept Int values only.".into());
        };
        let mapped = source
            .checked_mul(self.scale)
            .and_then(|scaled| scaled.checked_add(self.offset))
            .ok_or_else(|| {
                "Integer data-flow adapter overflowed checked i64 arithmetic.".to_owned()
            })?;
        Ok(StateValue::Int(mapped))
    }
}

/// Versioned on-disk envelope used by the optional package sidecar.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DataFlowPortContractsFile {
    pub schema_version: u32,
    pub contracts: Vec<DataFlowPortContract>,
}

/// Versioned package envelope for additive signal-family declarations.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DataFlowPortSignalContractsFile {
    pub schema_version: u32,
    pub contracts: Vec<DataFlowPortSignalContract>,
}

/// Versioned package envelope for sampled-port clock declarations.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DataFlowPortClockContractsFile {
    pub schema_version: u32,
    pub contracts: Vec<DataFlowPortClockContract>,
}

/// Versioned package envelope for explicit numeric edge adapters.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DataFlowNumericAdaptersFile {
    pub schema_version: u32,
    pub adapters: Vec<DataFlowNumericAdapterSpec>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DataFlowUnitConversionsFile {
    pub schema_version: u32,
    pub conversions: Vec<DataFlowUnitConversionSpec>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DataFlowFloatSeriesAdaptersFile {
    pub schema_version: u32,
    pub adapters: Vec<DataFlowFloatSeriesAdapterSpec>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DataFlowIntAdaptersFile {
    pub schema_version: u32,
    pub adapters: Vec<DataFlowIntAdapterSpec>,
}

/// Validate optional endpoint contracts against the canonical application's existing graph.
///
/// An edge with either endpoint declared must have both endpoints declared. Its source and
/// destination port types must agree with the existing edge type; units must be compatible with
/// the edge's source and target units. Edges with neither endpoint declared retain legacy
/// behavior, allowing packages to adopt contracts incrementally.
pub fn validate_data_flow_port_contracts(
    ir: &ApplicationIr,
    contracts: &[DataFlowPortContract],
) -> Result<(), String> {
    let node_ids: BTreeSet<&str> = ir
        .data_flow_nodes
        .iter()
        .map(|node| node.id.as_str())
        .collect();
    let mut ports = BTreeMap::new();
    for contract in contracts {
        if contract.node_id.trim().is_empty() || contract.port_id.trim().is_empty() {
            return Err("Data-flow port contracts require non-empty node and port IDs.".into());
        }
        if !node_ids.contains(contract.node_id.as_str()) {
            return Err(format!(
                "Data-flow port contract references unknown node '{}'.",
                contract.node_id
            ));
        }
        let key = (
            contract.node_id.as_str(),
            contract.port_id.as_str(),
            contract.direction,
        );
        if ports.insert(key, contract).is_some() {
            return Err(format!(
                "Duplicate data-flow port contract '{}:{}:{:?}'.",
                contract.node_id, contract.port_id, contract.direction
            ));
        }
    }

    for edge in &ir.data_flow_edges {
        validate_edge_contract(edge, &ports)?;
    }
    Ok(())
}

/// Validate optional signal-family metadata against existing typed ports and graph edges.
///
/// This is an additive companion to `validate_data_flow_port_contracts`; it does not change the
/// public port-contract schema or infer conversion behavior. An edge with signal metadata on
/// either endpoint must declare matching metadata on both endpoints.
pub fn validate_data_flow_port_signal_contracts(
    ir: &ApplicationIr,
    port_contracts: &[DataFlowPortContract],
    signal_contracts: &[DataFlowPortSignalContract],
) -> Result<(), String> {
    validate_data_flow_port_contracts(ir, port_contracts)?;
    let ports: BTreeSet<(&str, &str, DataFlowPortDirection)> = port_contracts
        .iter()
        .map(|port| (port.node_id.as_str(), port.port_id.as_str(), port.direction))
        .collect();
    let mut signals = BTreeMap::new();
    for signal in signal_contracts {
        let key = (
            signal.node_id.as_str(),
            signal.port_id.as_str(),
            signal.direction,
        );
        if !ports.contains(&key) {
            return Err(format!(
                "Data-flow signal contract references undeclared port '{}:{}:{:?}'.",
                signal.node_id, signal.port_id, signal.direction
            ));
        }
        if signals.insert(key, signal.signal_kind).is_some() {
            return Err(format!(
                "Duplicate data-flow signal contract '{}:{}:{:?}'.",
                signal.node_id, signal.port_id, signal.direction
            ));
        }
    }
    for edge in &ir.data_flow_edges {
        let output = signals.get(&(
            edge.from_node.as_str(),
            edge.from_port.as_str(),
            DataFlowPortDirection::Output,
        ));
        let input = signals.get(&(
            edge.to_node.as_str(),
            edge.to_port.as_str(),
            DataFlowPortDirection::Input,
        ));
        match (output, input) {
            (None, None) => {}
            (Some(source), Some(destination)) if source == destination => {}
            (source, destination) => {
                return Err(format!(
                    "Data-flow edge '{}' signal kinds {:?} -> {:?} must both be declared and compatible.",
                    edge.id, source, destination
                ));
            }
        }
    }
    Ok(())
}

/// Validate optional sampled-port clock bindings against the existing graph and port families.
///
/// If either endpoint of an edge declares a clock, both endpoints must declare exactly the same
/// family and rate. Clock bindings are limited to ports explicitly classified as Sampled.
pub fn validate_data_flow_port_clock_contracts(
    ir: &ApplicationIr,
    port_contracts: &[DataFlowPortContract],
    signal_contracts: &[DataFlowPortSignalContract],
    clock_contracts: &[DataFlowPortClockContract],
) -> Result<(), String> {
    validate_data_flow_port_signal_contracts(ir, port_contracts, signal_contracts)?;
    let ports: BTreeSet<(&str, &str, DataFlowPortDirection)> = port_contracts
        .iter()
        .map(|port| (port.node_id.as_str(), port.port_id.as_str(), port.direction))
        .collect();
    let signals: BTreeMap<(&str, &str, DataFlowPortDirection), DataFlowSignalKind> =
        signal_contracts
            .iter()
            .map(|signal| {
                (
                    (
                        signal.node_id.as_str(),
                        signal.port_id.as_str(),
                        signal.direction,
                    ),
                    signal.signal_kind,
                )
            })
            .collect();
    let mut clocks = BTreeMap::new();
    for contract in clock_contracts {
        if contract.node_id.trim().is_empty() || contract.port_id.trim().is_empty() {
            return Err(
                "Data-flow port clock contracts require non-empty node and port IDs.".into(),
            );
        }
        let key = (
            contract.node_id.as_str(),
            contract.port_id.as_str(),
            contract.direction,
        );
        if !ports.contains(&key) {
            return Err(format!(
                "Data-flow clock contract references undeclared port '{}:{}:{:?}'.",
                contract.node_id, contract.port_id, contract.direction
            ));
        }
        contract.clock_domain.validate()?;
        match signals.get(&key) {
            Some(DataFlowSignalKind::Sampled) => {}
            Some(DataFlowSignalKind::Frame)
                if matches!(contract.clock_domain, StreamClockDomain::Frames { .. }) => {}
            _ => {
                return Err(format!(
                    "Data-flow clock contract '{}:{}:{:?}' requires Sampled, or Frame with a frame clock.",
                    contract.node_id, contract.port_id, contract.direction
                ));
            }
        }
        if clocks.insert(key, contract.clock_domain).is_some() {
            return Err(format!(
                "Duplicate data-flow clock contract '{}:{}:{:?}'.",
                contract.node_id, contract.port_id, contract.direction
            ));
        }
    }

    for edge in &ir.data_flow_edges {
        let output = clocks.get(&(
            edge.from_node.as_str(),
            edge.from_port.as_str(),
            DataFlowPortDirection::Output,
        ));
        let input = clocks.get(&(
            edge.to_node.as_str(),
            edge.to_port.as_str(),
            DataFlowPortDirection::Input,
        ));
        match (output, input) {
            (None, None) => {}
            (Some(output), Some(input)) if output == input => {}
            _ => {
                return Err(format!(
                    "Data-flow edge '{}' requires both endpoint clocks to declare the same family and rate.",
                    edge.id
                ));
            }
        }
    }
    Ok(())
}

/// Validate explicit numeric adapters against existing graph edges and optional port contracts.
pub fn validate_data_flow_numeric_adapters(
    ir: &ApplicationIr,
    port_contracts: &[DataFlowPortContract],
    adapters: &[DataFlowNumericAdapterSpec],
) -> Result<(), String> {
    validate_data_flow_port_contracts(ir, port_contracts)?;
    let edges: BTreeMap<&str, &DataFlowEdgeSpec> = ir
        .data_flow_edges
        .iter()
        .map(|edge| (edge.id.as_str(), edge))
        .collect();
    if edges.len() != ir.data_flow_edges.len() {
        return Err("Data-flow numeric adapters require unique edge IDs.".into());
    }
    let ports: BTreeMap<(&str, &str, DataFlowPortDirection), &DataFlowPortContract> =
        port_contracts
            .iter()
            .map(|port| {
                (
                    (port.node_id.as_str(), port.port_id.as_str(), port.direction),
                    port,
                )
            })
            .collect();
    let mut seen = BTreeSet::new();
    for adapter in adapters {
        if adapter.edge_id.trim().is_empty() || !seen.insert(adapter.edge_id.as_str()) {
            return Err(format!(
                "Invalid or duplicate data-flow numeric adapter '{}'.",
                adapter.edge_id
            ));
        }
        let edge = edges.get(adapter.edge_id.as_str()).ok_or_else(|| {
            format!(
                "Data-flow numeric adapter references unknown edge '{}'.",
                adapter.edge_id
            )
        })?;
        if edge.value_type != StateValueType::Float {
            return Err(format!(
                "Data-flow numeric adapter '{}' requires a Float edge.",
                edge.id
            ));
        }
        adapter
            .source_mapping
            .validate()
            .map_err(|error| format!("Adapter '{}' source mapping: {error}", edge.id))?;
        adapter
            .target_mapping
            .validate()
            .map_err(|error| format!("Adapter '{}' target mapping: {error}", edge.id))?;
        let target_unit = edge.target_unit.unwrap_or(edge.unit);
        if adapter.source_mapping.unit != edge.unit || adapter.target_mapping.unit != target_unit {
            return Err(format!(
                "Data-flow numeric adapter '{}' mapping units {:?} -> {:?} must match edge units {:?} -> {:?}.",
                edge.id,
                adapter.source_mapping.unit,
                adapter.target_mapping.unit,
                edge.unit,
                target_unit
            ));
        }
        if let Some(output) = ports.get(&(
            edge.from_node.as_str(),
            edge.from_port.as_str(),
            DataFlowPortDirection::Output,
        )) && output.unit != adapter.source_mapping.unit
        {
            return Err(format!(
                "Data-flow numeric adapter '{}' source mapping unit does not match its output port.",
                edge.id
            ));
        }
        if let Some(input) = ports.get(&(
            edge.to_node.as_str(),
            edge.to_port.as_str(),
            DataFlowPortDirection::Input,
        )) && input.unit != adapter.target_mapping.unit
        {
            return Err(format!(
                "Data-flow numeric adapter '{}' target mapping unit does not match its input port.",
                edge.id
            ));
        }
    }
    Ok(())
}

/// Validate explicit physical unit conversions against their edge and endpoint port contracts.
pub fn validate_data_flow_unit_conversions(
    ir: &ApplicationIr,
    port_contracts: &[DataFlowPortContract],
    conversions: &[DataFlowUnitConversionSpec],
) -> Result<(), String> {
    validate_data_flow_port_contracts(ir, port_contracts)?;
    let edges: BTreeMap<&str, &DataFlowEdgeSpec> = ir
        .data_flow_edges
        .iter()
        .map(|edge| (edge.id.as_str(), edge))
        .collect();
    let ports: BTreeMap<(&str, &str, DataFlowPortDirection), &DataFlowPortContract> =
        port_contracts
            .iter()
            .map(|port| {
                (
                    (port.node_id.as_str(), port.port_id.as_str(), port.direction),
                    port,
                )
            })
            .collect();
    let mut seen = BTreeSet::new();
    for spec in conversions {
        if spec.edge_id.trim().is_empty() || !seen.insert(spec.edge_id.as_str()) {
            return Err(format!(
                "Invalid or duplicate data-flow unit conversion '{}'.",
                spec.edge_id
            ));
        }
        let edge = edges.get(spec.edge_id.as_str()).ok_or_else(|| {
            format!(
                "Data-flow unit conversion references unknown edge '{}'.",
                spec.edge_id
            )
        })?;
        if !matches!(
            edge.value_type,
            StateValueType::Float | StateValueType::FloatSeries
        ) {
            return Err(format!(
                "Data-flow unit conversion '{}' requires a Float or FloatSeries edge.",
                edge.id
            ));
        }
        let (source_unit, target_unit) = spec.conversion.units();
        if edge.unit != source_unit || edge.target_unit.unwrap_or(edge.unit) != target_unit {
            return Err(format!(
                "Data-flow unit conversion '{}' requires edge units {:?} -> {:?}, found {:?} -> {:?}.",
                edge.id,
                source_unit,
                target_unit,
                edge.unit,
                edge.target_unit.unwrap_or(edge.unit)
            ));
        }
        if let Some(output) = ports.get(&(
            edge.from_node.as_str(),
            edge.from_port.as_str(),
            DataFlowPortDirection::Output,
        )) && output.unit != source_unit
        {
            return Err(format!(
                "Data-flow unit conversion '{}' source unit does not match its output port.",
                edge.id
            ));
        }
        if let Some(input) = ports.get(&(
            edge.to_node.as_str(),
            edge.to_port.as_str(),
            DataFlowPortDirection::Input,
        )) && input.unit != target_unit
        {
            return Err(format!(
                "Data-flow unit conversion '{}' target unit does not match its input port.",
                edge.id
            ));
        }
    }
    Ok(())
}

/// Validate explicit FloatSeries adapters against existing graph edges and optional port units.
pub fn validate_data_flow_float_series_adapters(
    ir: &ApplicationIr,
    port_contracts: &[DataFlowPortContract],
    adapters: &[DataFlowFloatSeriesAdapterSpec],
) -> Result<(), String> {
    validate_data_flow_port_contracts(ir, port_contracts)?;
    let edges: BTreeMap<&str, &DataFlowEdgeSpec> = ir
        .data_flow_edges
        .iter()
        .map(|edge| (edge.id.as_str(), edge))
        .collect();
    if edges.len() != ir.data_flow_edges.len() {
        return Err("FloatSeries adapters require unique data-flow edge IDs.".into());
    }
    let ports: BTreeMap<(&str, &str, DataFlowPortDirection), &DataFlowPortContract> =
        port_contracts
            .iter()
            .map(|port| {
                (
                    (port.node_id.as_str(), port.port_id.as_str(), port.direction),
                    port,
                )
            })
            .collect();
    let mut seen = BTreeSet::new();
    for adapter in adapters {
        if adapter.edge_id.trim().is_empty() || !seen.insert(adapter.edge_id.as_str()) {
            return Err(format!(
                "Invalid or duplicate FloatSeries adapter '{}'.",
                adapter.edge_id
            ));
        }
        let edge = edges.get(adapter.edge_id.as_str()).ok_or_else(|| {
            format!(
                "FloatSeries adapter references unknown edge '{}'.",
                adapter.edge_id
            )
        })?;
        if edge.value_type != StateValueType::FloatSeries {
            return Err(format!(
                "FloatSeries adapter '{}' requires a FloatSeries edge.",
                edge.id
            ));
        }
        adapter.source_mapping.validate().map_err(|error| {
            format!("FloatSeries adapter '{}' source mapping: {error}", edge.id)
        })?;
        adapter.target_mapping.validate().map_err(|error| {
            format!("FloatSeries adapter '{}' target mapping: {error}", edge.id)
        })?;
        let target_unit = edge.target_unit.unwrap_or(edge.unit);
        if adapter.source_mapping.unit != edge.unit || adapter.target_mapping.unit != target_unit {
            return Err(format!(
                "FloatSeries adapter '{}' mapping units {:?} -> {:?} must match edge units {:?} -> {:?}.",
                edge.id,
                adapter.source_mapping.unit,
                adapter.target_mapping.unit,
                edge.unit,
                target_unit
            ));
        }
        if let Some(output) = ports.get(&(
            edge.from_node.as_str(),
            edge.from_port.as_str(),
            DataFlowPortDirection::Output,
        )) && output.unit != adapter.source_mapping.unit
        {
            return Err(format!(
                "FloatSeries adapter '{}' source mapping unit does not match its output port.",
                edge.id
            ));
        }
        if let Some(input) = ports.get(&(
            edge.to_node.as_str(),
            edge.to_port.as_str(),
            DataFlowPortDirection::Input,
        )) && input.unit != adapter.target_mapping.unit
        {
            return Err(format!(
                "FloatSeries adapter '{}' target mapping unit does not match its input port.",
                edge.id
            ));
        }
    }
    Ok(())
}

/// Validate exact integer affine adapters against existing Int edges and port units.
pub fn validate_data_flow_int_adapters(
    ir: &ApplicationIr,
    port_contracts: &[DataFlowPortContract],
    adapters: &[DataFlowIntAdapterSpec],
) -> Result<(), String> {
    validate_data_flow_port_contracts(ir, port_contracts)?;
    let edges: BTreeMap<&str, &DataFlowEdgeSpec> = ir
        .data_flow_edges
        .iter()
        .map(|edge| (edge.id.as_str(), edge))
        .collect();
    if edges.len() != ir.data_flow_edges.len() {
        return Err("Integer adapters require unique data-flow edge IDs.".into());
    }
    let mut seen = BTreeSet::new();
    for adapter in adapters {
        if adapter.edge_id.trim().is_empty() || !seen.insert(adapter.edge_id.as_str()) {
            return Err(format!(
                "Invalid or duplicate integer adapter '{}'.",
                adapter.edge_id
            ));
        }
        let edge = edges.get(adapter.edge_id.as_str()).ok_or_else(|| {
            format!(
                "Integer adapter references unknown edge '{}'.",
                adapter.edge_id
            )
        })?;
        if edge.value_type != StateValueType::Int {
            return Err(format!(
                "Integer adapter '{}' requires an Int edge.",
                edge.id
            ));
        }
        let target_unit = edge.target_unit.unwrap_or(edge.unit);
        if edge.unit != target_unit {
            return Err(format!(
                "Integer adapter '{}' cannot convert physical units {:?} -> {:?}.",
                edge.id, edge.unit, target_unit
            ));
        }
    }
    Ok(())
}

fn validate_edge_contract<'a>(
    edge: &DataFlowEdgeSpec,
    ports: &BTreeMap<(&'a str, &'a str, DataFlowPortDirection), &'a DataFlowPortContract>,
) -> Result<(), String> {
    let output = ports.get(&(
        edge.from_node.as_str(),
        edge.from_port.as_str(),
        DataFlowPortDirection::Output,
    ));
    let input = ports.get(&(
        edge.to_node.as_str(),
        edge.to_port.as_str(),
        DataFlowPortDirection::Input,
    ));
    let (Some(output), Some(input)) = (output, input) else {
        if output.is_some() || input.is_some() {
            return Err(format!(
                "Data-flow edge '{}' must declare both endpoint port contracts when either is declared.",
                edge.id
            ));
        }
        return Ok(());
    };

    if output.value_type != edge.value_type || input.value_type != edge.value_type {
        return Err(format!(
            "Data-flow edge '{}' type {:?} does not match output {:?} and input {:?} port contracts.",
            edge.id, edge.value_type, output.value_type, input.value_type
        ));
    }
    let target_unit = edge.target_unit.unwrap_or(edge.unit);
    if !output.unit.is_compatible_with(edge.unit) || !input.unit.is_compatible_with(target_unit) {
        return Err(format!(
            "Data-flow edge '{}' units {:?} -> {:?} do not match output {:?} and input {:?} port contracts.",
            edge.id, edge.unit, target_unit, output.unit, input.unit
        ));
    }
    Ok(())
}
