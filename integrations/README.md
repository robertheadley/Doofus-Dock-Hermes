# Doofus integrations

The two packages call the same Rust executable. Build it with `cargo build --locked --release -p doofus-cli` and make `doofus-cli` available on the host's PATH. No Python or gateway is required for the inspection tools.

`antigravity/` uses the native Antigravity plugin format. Validate it with `agy plugin validate ./integrations/antigravity` before local installation. `codex/` uses the Codex compatibility plugin format with bundled hooks. Review and trust the hook in Codex before it runs. The packages are provided for manual installation and do not change global configuration.

The session-start hooks supply guidance. They do not enforce a security boundary or grant permissions. The MCP tools inspect caller-supplied contracts and plans. They do not authenticate inputs, record task state, verify evidence, or execute work. The existing task ledger and evidence remain authoritative.

The CLI accepts JSON on stdin for `plan_schedule`, `plan_inspect`, `claim_inspect`, `provenance_inspect`, `albers_analyze`, `memory_project`, `ui_inspect` and `ui_patch_inspect`. Run `doofus-cli mcp` for the newline-delimited MCP stdio server. Host adapters for launching Codex or Antigravity sessions remain unimplemented.

The Codex package was installed and listed in an isolated local marketplace. Antigravity's strict manifest validator was run with the executable on PATH. Live agent sessions and hook trust activation were not tested. Current OpenAI documentation describes bundled hooks for manually installed Codex desktop plugins, with explicit hook trust required.
