#![forbid(unsafe_code)]
//! Shared CLI and MCP transport for read-only core inspections.
use doofus_core::{
    governance::{AuditProjection, TaskContract, inspect_final_claim, inspect_plan},
    planning::dependency_schedule,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{BufRead, Read};

pub const MAX_FRAME: u64 = 2 * 1024 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScheduleInput {
    plan: Value,
    completed: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InspectInput {
    contract: TaskContract,
    plan: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProvenanceInput {
    scopes: Vec<String>,
    reports: BTreeMap<String, Value>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MemoryInput {
    records: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UiInput {
    revision: String,
    rules: Vec<doofus_core::ui_grammar::UiRule>,
    observations: Vec<doofus_core::ui_grammar::UiObservation>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UiPatchInput {
    proposal: doofus_core::ui_patch::UiPatchProposal,
    current: Option<doofus_core::ui_patch::UiPatchParameters>,
    current_revision: u64,
    expected_revision: u64,
}

pub fn inspect(operation: &str, input: Value) -> Result<Value, String> {
    match operation {
        "plan_schedule" => {
            let input: ScheduleInput = serde_json::from_value(input).map_err(|e| e.to_string())?;
            Ok(dependency_schedule(&input.plan, &input.completed))
        }
        "plan_inspect" => {
            let input: InspectInput = serde_json::from_value(input).map_err(|e| e.to_string())?;
            Ok(inspect_plan(&input.contract, &input.plan))
        }
        "claim_inspect" => {
            let audit: AuditProjection =
                serde_json::from_value(input).map_err(|e| e.to_string())?;
            Ok(inspect_final_claim(&audit))
        }
        "provenance_inspect" => {
            let input: ProvenanceInput =
                serde_json::from_value(input).map_err(|e| e.to_string())?;
            doofus_core::provenance_gate::check(&input.scopes, &input.reports)
                .map_err(str::to_owned)
        }
        "albers_analyze" => {
            let input = serde_json::from_value(input).map_err(|e| e.to_string())?;
            serde_json::to_value(doofus_core::albers::analyze(input).map_err(str::to_owned)?)
                .map_err(|e| e.to_string())
        }
        "memory_project" => {
            let input: MemoryInput = serde_json::from_value(input).map_err(|e| e.to_string())?;
            if input.records.len() > 4096 {
                return Err("too many memory records".into());
            }
            let records = input
                .records
                .iter()
                .map(|s| doofus_core::memory_legacy::parse_record(s.as_bytes()))
                .collect::<Result<Vec<_>, _>>()
                .map_err(str::to_owned)?;
            serde_json::to_value(
                doofus_core::memory_urne::project(&records).map_err(str::to_owned)?,
            )
            .map_err(|e| e.to_string())
        }
        "ui_inspect" => {
            let input: UiInput = serde_json::from_value(input).map_err(|e| e.to_string())?;
            doofus_core::ui_grammar::inspect(&input.revision, &input.rules, &input.observations)
                .map_err(str::to_owned)
        }
        "ui_patch_inspect" => {
            let input: UiPatchInput = serde_json::from_value(input).map_err(|e| e.to_string())?;
            doofus_core::ui_patch::inspect(
                &input.proposal,
                input.current,
                input.current_revision,
                input.expected_revision,
            )
        }
        _ => Err("unknown inspection".into()),
    }
}

pub fn read_frame(reader: &mut impl BufRead) -> Result<Option<Vec<u8>>, String> {
    let mut frame = Vec::new();
    reader
        .take(MAX_FRAME + 1)
        .read_until(b'\n', &mut frame)
        .map_err(|e| e.to_string())?;
    if frame.len() as u64 > MAX_FRAME {
        return Err("input exceeds 2 MiB".into());
    }
    if frame.is_empty() {
        Ok(None)
    } else {
        Ok(Some(frame))
    }
}

pub fn tools() -> Value {
    json!({"tools":[
        {"name":"plan_schedule", "description":"Inspect dependency order and ready steps without changing the plan.",
         "inputSchema":{"type":"object", "properties":{"plan":{"type":"object"},
             "completed":{"type":"array","items":{"type":"string"}}},
             "required":["plan","completed"],"additionalProperties":false}},
        {"name":"plan_inspect", "description":"Check plan structure and coverage against a supplied contract. Does not verify evidence or authorize execution.",
         "inputSchema":{"type":"object", "properties":{
             "contract":{"type":"object","properties":{"task_id":{"type":"string"},
                 "revision":{"type":"integer","minimum":1},"requirements":{"type":"array","items":{
                     "type":"object","properties":{"id":{"type":"string"},"text":{"type":"string"},
                         "verification":{"type":"string"},"mandatory":{"type":"boolean"}},
                     "required":["id","text","verification","mandatory"]}}},
                 "required":["task_id","revision","requirements"]},"plan":{"type":"object"}},
             "required":["contract","plan"],"additionalProperties":false}},
        {"name":"claim_inspect", "description":"Check the consistency and freshness of a supplied audit projection. Does not authenticate evidence or authorize a final claim.",
         "inputSchema":{"type":"object","properties":{"status":{"type":"string"},
             "stale":{"type":"boolean"},"verified":{"type":"boolean"}},
             "required":["status","stale","verified"],"additionalProperties":false}},
        {"name":"provenance_inspect", "description":"Inspect scoped provenance recommendations for blockers. Reports remain unverified input.",
         "inputSchema":{"type":"object","properties":{"scopes":{"type":"array","items":{"type":"string"}},
             "reports":{"type":"object"}},"required":["scopes","reports"],"additionalProperties":false}},
        {"name":"albers_analyze", "description":"Measure contrast and state separation for resolved opaque sRGB colors.",
         "inputSchema":{"type":"object","properties":{"foreground":{"type":"string"},
             "background":{"type":"string"},"distinguish_from":{"type":"string"}},
             "required":["foreground","background"],"additionalProperties":false}},
        {"name":"memory_project", "description":"Project checksum-checked canonical memory records into a read-only URNE view. Supply only records within the caller's authorized scope.",
         "inputSchema":{"type":"object","properties":{"records":{"type":"array","items":{"type":"string"}}},
             "required":["records"],"additionalProperties":false}},
        {"name":"ui_patch_inspect", "description":"Validate and describe a typed appearance proposal against a supplied revision. Host authorization and theme validation remain required. Never applies changes.",
         "inputSchema":{"type":"object","properties":{
             "proposal":{"type":"object","properties":{"schema_version":{"const":1},"title":{"type":"string"},"summary":{"type":"string"},
                 "parameters":{"$ref":"#/$defs/parameters"}},"required":["schema_version","title","summary","parameters"],"additionalProperties":false},
             "current":{"anyOf":[{"$ref":"#/$defs/parameters"},{"type":"null"}]},
             "current_revision":{"type":"integer","minimum":0},"expected_revision":{"type":"integer","minimum":0}},
             "$defs":{"parameters":{"type":"object","properties":{
                 "compact_spacing_px":{"type":"integer","minimum":2,"maximum":24},"widget_radius_px":{"type":"integer","minimum":0,"maximum":16},
                 "task_panel_width_px":{"type":"integer","minimum":220,"maximum":480},
                 "accent":{"enum":["theme","mono","green","cyan","nous","violet","red","orange"]},
                 "activity_rail_visible":{"type":"boolean"},"task_panel_visible":{"type":"boolean"}},
                 "required":["compact_spacing_px","widget_radius_px"],"additionalProperties":false}},
             "required":["proposal","current_revision","expected_revision"],"additionalProperties":false}},
        {"name":"ui_inspect", "description":"Compare resolved UI observations with declared revision-pinned rules. Interaction remains unverified.",
         "inputSchema":{"type":"object","properties":{"revision":{"type":"string"},
             "rules":{"type":"array","items":{"type":"object","properties":{
                 "id":{"type":"string"},"source":{"type":"string"},"revision":{"type":"string"},
                 "slot":{"type":"string"},"property":{"type":"string"},"expected":{"type":"string"}},
                 "required":["id","source","revision","slot","property","expected"]}},
             "observations":{"type":"array","items":{"type":"object","properties":{
                 "slot":{"type":"string"},"property":{"type":"string"},"value":{"type":"string"}},
                 "required":["slot","property","value"]}}},
             "required":["revision","rules","observations"],"additionalProperties":false}}
    ]})
}

fn rpc_error(id: Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc":"2.0","id":id,"error":{"code":code,"message":message}})
}

/// Process one MCP JSON-RPC message. Notifications never produce a response.
pub fn rpc(message: Value) -> Option<Value> {
    let id = message.get("id").cloned();
    let valid_id = id.as_ref().is_none_or(|v| v.is_string() || v.is_number());
    if message["jsonrpc"] != "2.0" || !message["method"].is_string() || !valid_id {
        return Some(rpc_error(Value::Null, -32600, "Invalid request"));
    }
    let id = id?;
    let result = match message["method"].as_str().unwrap() {
        "initialize" => {
            let version = message["params"]["protocolVersion"].as_str().unwrap_or("");
            if version.is_empty() {
                return Some(rpc_error(id, -32602, "protocolVersion is required"));
            }
            let version = match version {
                "2024-11-05" | "2025-03-26" | "2025-06-18" | "2025-11-25" => version,
                _ => "2025-06-18",
            };
            json!({"protocolVersion":version,"capabilities":{"tools":{"listChanged":false}},
                "serverInfo":{"name":"doofus","version":env!("CARGO_PKG_VERSION")}})
        }
        "ping" => json!({}),
        "tools/list" => tools(),
        "tools/call" => {
            let params = &message["params"];
            let Some(name) = params["name"].as_str() else {
                return Some(rpc_error(id, -32602, "tool name is required"));
            };
            if !matches!(
                name,
                "plan_schedule"
                    | "plan_inspect"
                    | "claim_inspect"
                    | "provenance_inspect"
                    | "albers_analyze"
                    | "memory_project"
                    | "ui_inspect"
                    | "ui_patch_inspect"
            ) {
                return Some(rpc_error(id, -32602, "unknown tool"));
            }
            match inspect(name, params["arguments"].clone()) {
                Ok(result) => {
                    json!({"content":[{"type":"text","text":result.to_string()}],"structuredContent":result,"isError":false})
                }
                Err(error) => json!({"content":[{"type":"text","text":error}],"isError":true}),
            }
        }
        _ => return Some(rpc_error(id, -32601, "Method not found")),
    };
    Some(json!({"jsonrpc":"2.0","id":id,"result":result}))
}

pub fn parse_rpc(frame: &[u8]) -> Option<Value> {
    match serde_json::from_slice(frame) {
        Ok(value) => rpc(value),
        Err(_) => Some(rpc_error(Value::Null, -32700, "Parse error")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rpc_respects_notifications_errors_and_read_only_tools() {
        assert!(rpc(json!({"jsonrpc":"2.0","method":"notifications/initialized"})).is_none());
        assert_eq!(parse_rpc(b"{").unwrap()["error"]["code"], -32700);
        assert_eq!(
            rpc(json!({"jsonrpc":"2.0","id":1,"method":"tools/list"})).unwrap()["result"]["tools"]
                .as_array()
                .unwrap()
                .len(),
            8
        );
        assert_eq!(
            rpc(json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"execute"}}))
                .unwrap()["error"]["code"],
            -32602
        );
        let result = rpc(json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"plan_schedule","arguments":{"plan":{"steps":[{"id":"s"}]},"completed":[]}}})).unwrap();
        assert_eq!(result["result"]["structuredContent"]["ready"], json!(["s"]));
    }
    #[test]
    fn frame_is_bounded() {
        let input = vec![b'x'; MAX_FRAME as usize + 1];
        assert!(read_frame(&mut std::io::Cursor::new(input)).is_err());
    }
}
