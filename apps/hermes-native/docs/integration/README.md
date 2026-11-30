# DoofusDock integration policy

Hermes and DoofusDock are maintained as coordinated projects, while each published Hermes build continues to consume an explicit immutable DoofusDock revision.

## Automated cycle

- `.github/workflows/doofusdock-integration.yml` runs daily and on manual dispatch. It checks the private upstream repository with the read-only `DOOFUSDOCK_READ_KEY` secret.
- The initial report in `doofusdock-update-review.json` compares the current consumed pin with the candidate upstream revision and retains changed paths, public declarations, and categorized framework capability areas. `doofusdock-framework-diff.json` records UCM and public-interface changes. `doofusdock-urne-diff.json` compares deterministic URNE node and edge identities and content against the pinned baseline.
- The sync tool checks every Cargo pin and lockfile, compares all vendored source files, and prepares a three-way refresh while preserving declared Hermes overlays. Any unexplained file drift fails closed.
- The workflow diffs UCM manifests and URNE projections before refreshing. It regenerates `framework-capability-manifest.json` from the exact candidate revision before running locked Hermes, rev1, DoofusDock, and UCM checks. The URNE baseline changes only in the isolated run after every validation gate passes. This keeps the generated UCM projection aligned with the vendored source.
- The workflow runs only from `main`. After all gates pass, it commits the isolated candidate directly to `main` using the GitHub Actions token and a normal fast-forward push. It never force-pushes; branch protection or a racing main update causes a visible failure and preserves the prior main revision. The validation receipt is explicitly pre-promotion: its `hermes_base_revision` identifies the workflow checkout, while `upstream_revision`, step outcomes, and the workflow run identify the tested candidate. The GitHub Actions job result and a fresh `main` ref check are the promotion evidence.

## Current candidate reviewed 2026-11-30

- Previous consumed revision: `197d1ffdcc18b8667aafbf64718fdc1b94276253`.
- Candidate upstream `main`: `7db517938841b55216a5f4fab669d21667cf7c48`.
- Relevant additions: bounded incremental A2UI stream parsing and `render.theme.animated_slot_reuse`. Hermes directly reuses the upstream parser for newline-complete events while keeping fence ownership, the transcript size cap and the read-only adapter boundary. Focused parser tests pass 11/11; live Gateway and packaged acceptance remain open. Direct interactive-surface action dispatch remains deferred.
- Candidate validation passed 865 Hermes tests: 845 native library, 17 automation protocol, and 3 launcher tests. Status-tab tests passed 2/2, A2UI parser tests 11/11, and DoofusDock sync/URNE tests 14/14. The refreshed isolated receipt is `doofusdock-validation-20261130-r2.json`; the earlier receipt is preserved as historical evidence.
- Hosted no-update audit run `46377848744` completed successfully on commit `bdfbfede9f44c032ee7582cfa640631446db65d3`: private-source access, pin/vendor audit, UCM/public-interface diff, URNE diff, sync tests, receipt, and artifact passed. The run skipped refresh, Clippy, full workspace/vendor tests, and promotion because the consumed and available revisions matched. Its exact receipt is `doofusdock-validation-20261130-actions-46377848744.json`; full local candidate validation remains in the r2 receipt.
- The source-delta review also includes unrelated compiler/demo/GPU work. Those features do not become Hermes runtime commitments merely because their framework source is available.

## Session-start and safe-checkpoint audit

When a local DoofusDock checkout is available, run the read-only sync audit at the start of a Hermes Native work session and before a release or dependency-sensitive checkpoint:

```powershell
python apps/hermes-native/tools/doofusdock_sync.py `
  --repo . `
  --upstream-repo <path-to-DoofusDock-checkout> `
  --upstream-ref main `
  --output apps/hermes-native/docs/integration/doofusdock-update-review.json
```

The audit only reports pins, lockfiles, vendor overlays, and whether an update is available. Run `--prepare-update` only in a disposable candidate worktree. This repository does not install a machine-local session hook; the daily and manual GitHub workflow supplies the unattended check. Do not change the Hermes pin until the candidate validation gates pass.

## Cadence, limits, and rollback

The existing cadence is daily plus manual dispatch; it is not a per-session hook. A manual run is available before a release. Hosted run `46377848744` verified that the private upstream read key was available to the workflow and that the audit completed. Because it was a no-update audit, it did not exercise the update-specific build/test/promotion path. A future update still requires its own hosted candidate receipt and successful promotion evidence; branch protection or a racing main update can reject the push safely.

Rollback is a follow-up commit on `main` that restores the previous known-good revision pin. Preserve Hermes overlay changes and all operator profile/session data. Do not claim runtime compatibility for providers, sessions, plugins, MCP, or themes from compilation alone; these require the corresponding Hermes acceptance scenario.

The A2UI runtime, permission-checked interaction dispatch, application promotion, and direct use of new framework stream APIs remain capability-map items until separately implemented and behavior-tested in Hermes.
The Hermes Native Capabilities → DoofusDock tab displays the committed status and capability crosswalk, the source/revision of the last committed validation receipt, and exact validation-step outcomes. It intentionally labels those values as repository snapshots. A Hermes-owned URNE integration graph and authenticated Debug Bridge endpoint remain deferred.

The 2026-11-30 status snapshot was regenerated from the immutable `7db517938841b55216a5f4fab669d21667cf7c48` source and now includes all 14 entries from the capability crosswalk. The UI lists both partial and deferred Hermes runtime capabilities. The hosted run above remains a no-update audit; the separate `doofusdock-validation-20261130-r2.json` receipt is the evidence for the full local candidate validation.

The current `31caf02` Windows package passed headless navigation of 11 routes/tabs and package-backed restoration of a completed 9-message session both before and after a cold restart of its disposable Gateway. Receipts are under `apps/hermes-native/artifacts/agent-ui/portable-package-ui-smoke-31caf024-2026-11-30T09-51-04-139Z.json` and `portable-cold-gateway-resume-before_gateway_restart-2026-11-30T09-53-28-038Z.json` / `portable-cold-gateway-resume-after_gateway_restart-2026-11-30T09-55-35-209Z.json`. These checks do not establish a visible-display launch or a provider-backed tool turn through the package.
