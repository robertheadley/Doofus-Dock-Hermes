use doofus_maintenance::{compare, make_baseline, read_json, write_json};
use serde_json::json;
use std::path::PathBuf;

fn run() -> Result<(), String> {
    let mut baseline = None;
    let mut candidate = None;
    let mut revision = None;
    let mut output = None;
    let mut update = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--baseline" => {
                baseline = Some(PathBuf::from(
                    args.next().ok_or("--baseline requires a path")?,
                ))
            }
            "--candidate" => {
                candidate = Some(PathBuf::from(
                    args.next().ok_or("--candidate requires a path")?,
                ))
            }
            "--candidate-revision" => {
                revision = Some(
                    args.next()
                        .ok_or("--candidate-revision requires a revision")?,
                )
            }
            "--output" => {
                output = Some(PathBuf::from(
                    args.next().ok_or("--output requires a path")?,
                ))
            }
            "--update-baseline" => update = true,
            "--help" | "-h" => {
                println!(
                    "Usage: compare-urne-projection --baseline PATH --candidate PATH --candidate-revision SHA [--output PATH] [--update-baseline]"
                );
                return Ok(());
            }
            _ => return Err(format!("unknown argument {arg}")),
        }
    }
    let baseline = baseline.ok_or("--baseline is required")?;
    let candidate = candidate.ok_or("--candidate is required")?;
    let revision = revision.ok_or("--candidate-revision is required")?;
    let old = read_json(&baseline)?;
    let new = read_json(&candidate)?;
    let mut result = compare(&old, &new, &revision)?;
    if update {
        write_json(&baseline, &make_baseline(&new, &revision)?)?;
        result["baseline_updated"] = json!(true);
    }
    if let Some(path) = output {
        write_json(&path, &result)?;
    }
    println!(
        "{}",
        serde_json::to_string_pretty(&result).map_err(|e| e.to_string())?
    );
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("URNE comparison failed: {error}");
        std::process::exit(2);
    }
}
