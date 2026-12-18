use serde_json::{Value, json};
use std::io::Write;
use std::process::{Command, Stdio};

fn call(args: &[&str], input: &str) -> (bool, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_doofus-cli"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    (
        output.status.success(),
        String::from_utf8(output.stdout).unwrap(),
    )
}

#[test]
fn stdio_handshake_and_tools_share_the_cli_implementation() {
    let requests = [
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        json!({"jsonrpc":"2.0","id":2,"method":"tools/list"}),
        json!({"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"plan_schedule","arguments":{"plan":{"steps":[{"id":"a"}]},"completed":[]}}}),
    ].map(|v| v.to_string()).join("\n") + "\n";
    let (ok, output) = call(&["mcp"], &requests);
    assert!(ok);
    let rows: Vec<Value> = output
        .lines()
        .map(|s| serde_json::from_str(s).unwrap())
        .collect();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0]["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(rows[1]["result"]["tools"].as_array().unwrap().len(), 7);
    let (ok, output) = call(
        &["plan_schedule"],
        r#"{"plan":{"steps":[{"id":"a"}]},"completed":[]}"#,
    );
    assert!(ok);
    assert_eq!(
        serde_json::from_str::<Value>(&output).unwrap(),
        rows[2]["result"]["structuredContent"]
    );
}

#[test]
fn hooks_match_their_hosts_and_invalid_inputs_fail() {
    for (host, field) in [("agy", "injectSteps"), ("codex", "hookSpecificOutput")] {
        let (ok, output) = call(&["hook", host, "session-start"], "");
        assert!(ok);
        assert!(
            serde_json::from_str::<Value>(&output)
                .unwrap()
                .get(field)
                .is_some()
        );
    }
    assert!(!call(&["claim_inspect"], "{}").0);
    let (ok, output) = call(
        &["albers_analyze"],
        r##"{"foreground":"#fff","background":"#000"}"##,
    );
    assert!(ok);
    assert_eq!(
        serde_json::from_str::<Value>(&output).unwrap()["wcag_contrast"]["ratio"],
        21.0
    );
}
