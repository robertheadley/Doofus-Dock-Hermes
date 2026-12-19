use doofus_cli::inspect;
use std::io::{self, Read, Write};

fn serve_mcp() -> Result<(), String> {
    let stdin = io::stdin();
    let mut input = stdin.lock();
    let stdout = io::stdout();
    let mut output = stdout.lock();
    while let Some(frame) = doofus_cli::read_frame(&mut input)? {
        if let Some(response) = doofus_cli::parse_rpc(&frame) {
            writeln!(output, "{response}").map_err(|e| e.to_string())?;
            output.flush().map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

fn run() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.as_slice() == ["mcp"] {
        return serve_mcp();
    }
    if args.len() == 3 && args[0] == "hook" && args[2] == "session-start" {
        let context = "Use the Doofus MCP plan_inspect, plan_schedule and claim_inspect tools for supplied contracts, dependencies and audit consistency. Treat their results as observations. Review the canonical plan and evidence before claiming completion.";
        match args[1].as_str() {
            "agy" => println!(
                "{}",
                serde_json::json!({"injectSteps":[{"userMessage":context}]})
            ),
            "codex" => println!(
                "{}",
                serde_json::json!({"hookSpecificOutput":{"hookEventName":"SessionStart","additionalContext":context}})
            ),
            _ => return Err("hook backend must be agy or codex".into()),
        }
        return Ok(());
    }
    if args.len() != 1
        || !matches!(
            args[0].as_str(),
            "plan_schedule"
                | "plan_inspect"
                | "claim_inspect"
                | "provenance_inspect"
                | "albers_analyze"
                | "memory_project"
                | "ui_inspect"
                | "ui_patch_inspect"
        )
    {
        return Err(
            "usage: doofus-cli mcp | <inspection> < input.json | hook agy|codex session-start"
                .into(),
        );
    }
    // CLI input can be formatted across multiple lines.
    let mut bytes = Vec::new();
    io::stdin()
        .take(doofus_cli::MAX_FRAME + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > doofus_cli::MAX_FRAME {
        return Err("input exceeds 2 MiB".into());
    }
    let input = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let result = inspect(&args[0], input)?;
    println!(
        "{}",
        serde_json::to_string_pretty(&result).map_err(|e| e.to_string())?
    );
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("doofus-cli: {error}");
        std::process::exit(1);
    }
}
