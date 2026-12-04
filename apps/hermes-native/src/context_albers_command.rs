//! Narrow, read-only command boundary for the deterministic Albers evaluator.

use crate::context_albers::{AlbersReport, analyze};
use serde::Serialize;
use std::io::{Read, Write};

const MAX_REQUEST_BYTES: usize = 1024;

#[derive(Serialize)]
struct Response {
    schema_version: u8,
    kind: &'static str,
    report: AlbersReport,
}

pub fn run(input: impl Read, mut output: impl Write) -> Result<(), &'static str> {
    let mut bytes = Vec::new();
    input
        .take((MAX_REQUEST_BYTES + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| "could not read Albers request")?;
    if bytes.len() > MAX_REQUEST_BYTES {
        return Err("Albers request exceeds its byte budget");
    }
    let input = serde_json::from_slice(&bytes).map_err(|_| "invalid Albers request")?;
    let response = Response {
        schema_version: 1,
        kind: "doofus_albers_color_check",
        report: analyze(input)?,
    };
    serde_json::to_writer(&mut output, &response).map_err(|_| "could not write Albers report")?;
    output
        .write_all(b"\n")
        .map_err(|_| "could not finish Albers report")
}
