//! Explicit capture, redaction review, and immutable context publication.

use crate::{context_output, memory_task_links::task_outputs, provenance_receipt, provenance_scan};
use regex::Regex;
use serde::Deserialize;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::Path;
use std::process::Stdio;
use std::sync::OnceLock;

const MAX_JSON: usize = 4 * 1024 * 1024;
const MAX_LITERAL_SECRETS: usize = 32;
const PLACEHOLDER: &str = "[redacted terminal line]";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    schema_version: u8,
    task_id: String,
    text: String,
    #[serde(default)]
    redact_literals: Vec<String>,
    action: Action,
}

#[derive(Deserialize)]
#[serde(tag = "operation", rename_all = "snake_case", deny_unknown_fields)]
enum Action {
    Preview,
    Publish { review_sha256: String },
}

fn credential_line() -> &'static Regex {
    static PATTERN: OnceLock<Regex> = OnceLock::new();
    PATTERN.get_or_init(|| {
        Regex::new(concat!(
            r"(?ix)",
            r"\b(?:authorization|bearer|password|passwd|passphrase|cookie|",
            r"api[-_\x20]?key|(?:access|refresh|auth|session)[-_\x20]?token|",
            r"client[-_\x20]?secret|private[-_\x20]?key|secret[-_\x20]?key)\b",
            r"|\b(?:[a-z0-9_]*_(?:token|secret|password|api_key))\s*[:=]",
            r"|\b(?:gh[pousr]_|github_pat_|xox[baprs]-|sk-(?:proj-|ant-)?|akia|asia)[a-z0-9_\-]{8,}",
            r"|[a-z][a-z0-9+.-]*://[^\s/@]+:[^\s/@]+@",
            r"|[?&](?:token|key|password|signature|secret)=",
        )).expect("valid built-in terminal redaction pattern")
    })
}

fn sanitized(text: &str, literals: &[String]) -> Result<(String, usize), &'static str> {
    if text.len() > context_output::MAX_CONTENT || text.is_empty() {
        return Err("terminal capture exceeds its content bounds or is empty");
    }
    if literals.len() > MAX_LITERAL_SECRETS
        || literals.iter().any(|literal| {
            !(4..=256).contains(&literal.len()) || literal.chars().any(char::is_control)
        })
    {
        return Err("invalid terminal capture literal redaction list");
    }
    // Reject control-bearing logs instead of attempting to interpret potentially
    // multiline terminal commands. Capture from a plain/no-color producer.
    let lines = context_output::parse_lines(text)?;
    let mut captured = String::with_capacity(text.len());
    let mut in_private_key = false;
    let mut redactions = 0;
    for line in lines {
        let upper = line.to_ascii_uppercase();
        let private_key_begin = upper.contains("-----BEGIN ") && upper.contains("PRIVATE KEY-----");
        let private_key_end = upper.contains("-----END ") && upper.contains("PRIVATE KEY-----");
        let hide = in_private_key
            || private_key_begin
            || private_key_end
            || credential_line().is_match(line)
            || literals.iter().any(|literal| line.contains(literal));
        in_private_key = (in_private_key || private_key_begin) && !private_key_end;
        if hide {
            captured.push_str(PLACEHOLDER);
            redactions += 1;
        } else {
            captured.push_str(line);
        }
        captured.push('\n');
        if captured.len() > context_output::MAX_CONTENT {
            return Err("redacted terminal capture exceeds its content bounds");
        }
    }
    Ok((captured, redactions))
}

fn review_digest(root: &Path, task_id: &str, redacted: &[u8]) -> String {
    let mut digest = Sha256::new();
    digest.update(b"doofus-terminal-review-v1\0");
    digest.update(root.as_os_str().as_encoded_bytes());
    digest.update(b"\0");
    digest.update(task_id);
    digest.update(b"\0");
    digest.update(redacted);
    format!("{:x}", digest.finalize())
}

fn require_local_ignore(root: &Path, digest: &str) -> Result<(), &'static str> {
    let (root, _) = provenance_scan::worktree(root)?;
    let relative = format!("{}/{digest}.txt", context_output::DIRECTORY);
    let ignored =
        provenance_scan::local_git_command(&root, &["check-ignore", "--quiet", "--", &relative])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|status| status.success());
    if !ignored {
        return Err("terminal capture target must be ignored by local Git rules and not tracked");
    }
    Ok(())
}

pub fn run(root: &Path, input: impl Read, mut output: impl Write) -> Result<(), &'static str> {
    if !root.is_absolute() {
        return Err("context project root must be explicit and absolute");
    }
    let mut bytes = Vec::new();
    input
        .take((MAX_JSON + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| "cannot read terminal capture request")?;
    if bytes.len() > MAX_JSON {
        return Err("terminal capture request exceeds byte limit");
    }
    let request: Request =
        serde_json::from_slice(&bytes).map_err(|_| "invalid terminal capture request")?;
    if request.schema_version != 1 {
        return Err("unsupported terminal capture schema version");
    }
    // The ledger is an existing local authority; this command never mutates it.
    task_outputs(root, &request.task_id)?;
    let (redacted, redacted_lines) = sanitized(&request.text, &request.redact_literals)?;
    let review_sha256 = review_digest(root, &request.task_id, redacted.as_bytes());
    let result = match request.action {
        Action::Preview => json!({
            "operation": "preview",
            "review_sha256": review_sha256,
            "redacted_lines": redacted_lines,
            "text": redacted,
        }),
        Action::Publish {
            review_sha256: expected,
        } => {
            if expected != review_sha256 {
                return Err(
                    "terminal capture does not match the reviewed project, task and content",
                );
            }
            let digest = format!("{:x}", Sha256::digest(redacted.as_bytes()));
            require_local_ignore(root, &digest)?;
            let digest = provenance_receipt::persist_terminal(
                &root.join(context_output::DIRECTORY),
                redacted.as_bytes(),
            )?;
            json!({
                "operation": "publish",
                "artifact_sha256": digest,
                "locator": context_output::locator(&digest),
                "redacted_lines": redacted_lines,
            })
        }
    };
    serde_json::to_writer(
        &mut output,
        &json!({
            "schema_version": 1, "kind": "doofus_task_terminal_capture",
            "task_id": request.task_id, "result": result,
        }),
    )
    .map_err(|_| "cannot write terminal capture response")?;
    output
        .write_all(b"\n")
        .map_err(|_| "cannot finish terminal capture response")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_known_credentials_multiline_private_keys_and_operator_literals() {
        let original = "Build ok\r\nAuthorization: Basic fake-value\r\n                     -----BEGIN OPENSSH PRIVATE KEY-----\nprivate-body\n                     -----END OPENSSH PRIVATE KEY-----\nuser-literal\nDone\n";
        let (safe, lines) = sanitized(original, &["user-literal".into()]).unwrap();
        assert_eq!(lines, 5);
        assert_eq!(
            safe,
            format!("Build ok\n{}Done\n", format!("{PLACEHOLDER}\n").repeat(5))
        );
        for secret in [
            "https://myuser:mypass@example.com",
            "token ghp_anExampleString",
            "BUILD_TOKEN=sample",
            "x?signature=fake",
        ] {
            assert_eq!(sanitized(secret, &[]).unwrap().1, 1);
        }
    }

    #[test]
    fn rejects_controls_and_binds_review_to_task_and_exact_normalized_bytes() {
        assert!(sanitized("Color\x1b[32mtext", &[]).is_err());
        assert!(sanitized("multiline\rsecret", &[]).is_err());
        assert!(sanitized("literal", &["x".into()]).is_err());
        assert_ne!(
            review_digest(Path::new("one"), "task", b"same"),
            review_digest(Path::new("two"), "task", b"same")
        );
        assert_ne!(
            review_digest(Path::new("project"), "one", b"output\n"),
            review_digest(Path::new("project"), "two", b"output\n")
        );
        assert_ne!(
            review_digest(Path::new("project"), "one", b"output\n"),
            review_digest(Path::new("project"), "one", b"output")
        );
    }
}
