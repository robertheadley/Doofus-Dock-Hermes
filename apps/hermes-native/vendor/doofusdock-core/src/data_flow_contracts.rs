//! Optional port declarations that strengthen the existing Application IR data-flow graph.
//!
//! This sidecar does not define a second graph. It binds types and units to the source/output
//! and destination/input ports already named by `DataFlowEdgeSpec`.

use crate::{ApplicationIr, DataFlowEdgeSpec, StateValueType};
use doofus_ucm::SemanticUnit;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

pub const DATA_FLOW_PORT_CONTRACTS_SCHEMA_VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DataFlowPortDirection {
    Input,
    Output,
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

/// Versioned on-disk envelope used by the optional package sidecar.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DataFlowPortContractsFile {
    pub schema_version: u32,
    pub contracts: Vec<DataFlowPortContract>,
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
