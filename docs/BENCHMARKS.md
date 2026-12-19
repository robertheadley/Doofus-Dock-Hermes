# Benchmarks

## Native synthetic input rendering, 2026-12-18

The [receipt](../apps/hermes-native/artifacts/agent-ui/chat-edition-input-render-adfe4b79-20261218.json) records ten samples and one warmup on Windows using source `adfe4b79`. Run `node apps/hermes-native/tools/measure_native_input_render.mjs` with the corresponding isolated native automation executable. The median was 47.94 ms and the 95th percentile was 51.74 ms. Timing includes protocol and PNG encoding. It does not measure physical input, display presentation, CPU, memory or event-loop lag. This is a diagnostic sample and establishes no before/after speedup.

## HUI-043 — keep the primary gateway responsive during Agent Plugin Update all

- **Scenario:** A local WebSocket fixture holds `plugins.manage action=update_all` until a profile-scoped `plugins.manage action=list` request has completed. Both requests use separate authenticated-socket worker paths in the after case. This isolates RPC scheduling; it is not a Hermes service throughput benchmark.
- **Method:** Run `cargo test -p hermes-native gateway::tests::long_plugin_update_all_does_not_block_primary_gateway_actor -- --nocapture`. The test timestamps the primary list request, waits for its receipt while update-all remains held, then releases update-all and records its RPC duration.
- **Environment:** Windows 11; local Rust test process; loopback TCP/WebSocket fixture; `hermes-native`; fixture compiled with the repository's pinned Rust dependencies.
- **Startup time:** Not measured; the test connects directly to an already-started local fixture.
- **Primary RPC latency before:** Equal to the remaining update-all duration because the serialized actor could not service the list request until update-all returned; the RPC timeout was 600 seconds.
- **Primary RPC latency after:** 64.323 ms in the recorded run, with update-all intentionally held until the list receipt arrived.
- **Update job duration:** 0.325 ms after the test released the held result. This does not represent actual plugin update duration.
- **Memory:** Not measured; this fixture validates scheduling behavior, not resident memory.
- **CPU:** Not measured; the operation is intentionally I/O-blocked and the test is not a CPU benchmark.
- **Event-loop lag:** Not applicable to this worker-level fixture. UI-frame scheduling is unchanged.
- **Limitations:** One local run proves the main actor can progress independently while the isolated RPC is pending. It does not measure authenticated Hermes latency, throughput under load, plugin job duration, or production resource use.

## HUI-044 — Transcript redraw allocation reduction (measurement pending)

- **Scenario:** Browse and scroll a long Hermes Native transcript containing large assistant Markdown bodies and a mix of A2UI and ordinary Markdown messages.
- **Method:** Code-level change verified with pointer/borrow regression tests and existing rendered transcript tests. A comparable visible Windows before/after frame-latency run has not yet been performed; the app window was minimized and was not manipulated.
- **Environment:** Windows worktree; Hermes source `8783054ef6cbafd86f10892241436862c1171a66`; DoofusDock `54ce0bf993ae48029ffb95c093df69be1e6e293a` during the initial focused run and `cc98db0d48ecfcc0c6bf86ba0ed9cf502254d197` after current-main revalidation.
- **Startup time:** Not measured; this change affects transcript redraw.
- **Latency before / after:** Not measured. The prior path cloned each message value and body; the updated path borrows ordinary string bodies and skips line splitting/rejoining when no A2UI fence exists. This is a structural observation, not a timing result.
- **Job duration:** Not applicable; no background job changed.
- **Memory:** Not measured.
- **CPU:** Not measured.
- **Event-loop lag:** Not measured.
- **Limitations:** This entry explicitly records pending measurement, not a successful benchmark. It does not establish that the app is faster in visible use. Transcript virtualization and Markdown layout optimization remain open.
- **Follow-up:** Obtain a visible, repeatable before/after long-transcript measurement with the same profile, transcript fixture, viewport and build mode; record frame p50/p95, scroll response, CPU, memory and event-loop delay before claiming a user-visible speedup.

## HUI-045 — DoofusDock Markdown cache candidate microbenchmark

- **Scenario:** Compare rendering a 2,548-byte Markdown document by parsing and rendering a semantic document on every egui frame with rendering the same cached A2UI `MarkdownView` surface.
- **Method:** In the isolated exact DoofusDock source checkout, run `cargo run --release --locked -p doofusdock-render-egui --example markdown_view_cache_bench --features markdown-rushdown`; 50 warmup frames and 500 timed frames per case.
- **Environment:** Windows 11; AMD Ryzen 7 5700; Rust `1.99.1 (58cf8f9c3 2026-10-13)`; release profile; DoofusDock `3fce86691afd1f7af948435c01d214c00b52bdc1`.
- **Startup time:** 15.068 ms setup; excludes process compile/startup from the per-frame samples.
- **Frame proxy before:** Parse plus render every frame: p50 562.40 μs, p95 711.60 μs; total 323.387 ms across warmup and samples.
- **Frame proxy after:** Cached A2UI MarkdownView: p50 344.60 μs, p95 409.60 μs; total 210.688 ms. The observed reduction is 38.7% p50 and 42.4% p95 in this synthetic headless fixture.
- **Job duration:** Not applicable; this is a repeated UI-frame microbenchmark.
- **Memory:** Not measured.
- **CPU:** Processor model recorded; utilization and per-case CPU time not measured.
- **Event-loop lag:** Not applicable to `egui::Context::run_ui` without a native window/event loop.
- **Limitations:** One candidate-framework run; not Hermes transcript rendering, a long-history fixture, a visible Windows scroll test, or comparative proof for `egui_commonmark`. It indicates that parse caching is worth evaluating after the pin is promoted; it does not establish an app-level speedup. The DoofusDock stream API currently reparses the accumulated prefix on each append.


### HUI-044 follow-up — accessibility label allocation (2026-12-03)

Full candidate tests exposed that replacing transcript accessibility labels with a generic label hid assistant text and tool rows from assistive technology. The label now includes rendered message content again, which formats one accessible string per rendered row each frame. The optimization still avoids deep-cloning writable transcript JSON and reuses borrowed message text for Markdown; it does not remove every per-row allocation. The clean f654606 candidate passes 857 Hermes library, 17 automation protocol and 3 launcher tests after the fix. Visible frame and scroll timing remain unmeasured.

## Doofus Code P0 portable navigation — 2026-12-16

- **Scenario:** Five fresh off-screen processes per Windows package, Gateway disabled. Compare baseline 1ff5b785 with candidate 78d3b689, including uncommitted candidate source fingerprint 2f615fe2566be6c9d4eb9506971e229b031e8811c05338e16748083cdec12174.
- **Method:** Run node apps/hermes-native/agent/acceptance/package-ui-timing.mjs with HERMES_BENCH_BASELINE and HERMES_BENCH_CANDIDATE pointing to verified package directories. The [raw receipt](../apps/hermes-native/artifacts/agent-ui/package-ui-timing-7ca8ac5c-c88d-4735-820a-c7070fcd49a2.json) contains all samples.
- **Environment:** Windows 10.0.26300, AMD Ryzen 7 5700, 16 logical CPUs, x64. Baseline and candidate ran sequentially with background load.
- **Startup to protocol ready:** p50 42.89 ms versus 43.11 ms. p95 95.51 ms versus 170.50 ms.
- **Action acknowledgement p50, ms:** Baseline Settings 729.21, Sessions 759.73, Capabilities 751.22. Candidate Settings 770.76, Sessions 737.60, Capabilities 835.40.
- **Memory:** Median working set 152.10 versus 155.43 MiB; private memory 163.66 versus 167.99 MiB.
- **CPU:** Median process delta 0.234 versus 0.344 seconds during navigation and sampling.
- **Job duration:** 61209 ms total.
- **Limitations:** Small sequential sample with background load. No speedup claim. Input-to-paint, frame timing, streaming, storage writes, widget transactions and native event-loop lag require separate measurement.

## Doofus Code P0 local widget and frame diagnostics — 2026-12-16

- **Scenario:** 1440×900 synthetic session, 200 headless egui frames, 20 composer clicks and 10 isolated SQLite widget install/update/rollback cycles.
- **Method:** cargo run --locked -p hermes-native --features agent-automation --example chat_edition_p0_bench. The [raw receipt](../apps/hermes-native/artifacts/agent-ui/chat-edition-p0-local-benchmark-20261216.json) includes source hashes and limitations.
- **Environment:** Windows x64, AMD Ryzen 7 5700, 16 logical CPUs, debug build. Release compilation and a full suite ran concurrently.
- **Startup:** App construction 3897.09 ms, first two headless frames 10.56 ms.
- **Frame and input proxy:** Frame p50 5.49 ms, p95 6.89 ms. Composer click plus one frame p50 16.78 ms, p95 17.95 ms.
- **Registry:** Install p50 1185.20 ms and p95 2033.58 ms. Update p50 1363.58 ms and p95 2204.13 ms. Rollback p50 1419.99 ms and p95 2272.19 ms.
- **Storage:** SQLite file grew from 32,768 to 237,568 bytes across ten cycles. File size does not measure physical write traffic.
- **Job duration:** 78,994.89 ms. CPU, memory and native event-loop lag were not isolated for this run.
- **Live stream:** [Real-model receipt](../apps/hermes-native/artifacts/agent-ui/live-streaming-ui-edit-2026-12-16T23-21-27-727Z.json) measured send to visible marker 2515.81 ms, preview 123.78 ms, apply 162.19 ms, and stop acknowledgement 9586.26 ms.
- **Live widget:** [Real-model receipt](../apps/hermes-native/artifacts/agent-ui/live-widget-result-2026-12-16T23-35-37-719Z.json) measured UI to observed registry install 2002.95 ms, update 3269.52 ms, rollback 3498.27 ms and second install 4121.82 ms. The polling interval and protocol overhead are included.
- **Limitations:** Single-run diagnostics, synthetic headless frame and input proxies, and off-screen model interaction. No paired physical input-to-paint, write-byte tracing, event-loop lag or speedup claim. See the earlier portable navigation sample for process CPU and memory observations.


## Doofus Code Windows process counters — 2026-12-17

The [baseline receipt](../apps/hermes-native/artifacts/agent-ui/chat-edition-process-baseline-20261217.json) measures the portable automation helper running the offline 1440×900 session fixture and accessibility inspection. The package used Doofus UI fd51326 and Hermes Native base 78d3b689. It ran for 850.402 ms, with a peak working set of 92,807,168 bytes and 0.515625 CPU seconds. The receipt contains seven samples and Windows process I/O transfer counters.

Reproduce with python apps/hermes-native/tools/measure_native_process.py --output <new-receipt.json> --scenario <description> --interval 0.1 -- <path-to-hermes-automation.exe> --viewport 1440x900 --session-cwd-fixture --inspect. The output path must be new. Counters cover the direct process, including non-disk I/O, and exclude child and GPU memory. They do not measure physical disk writes or application event-loop lag. The full Rust suite and release build ran concurrently, so timings are diagnostic.


### Published package process counters — 2026-12-17

The [candidate receipt](../apps/hermes-native/artifacts/agent-ui/chat-edition-process-candidate-ff158253.json) measures ff158253 with Doofus UI 9d71c751 using the same offline session inspection as the baseline. Duration was 609.634 ms, peak working set 91,660,288 bytes and CPU 0.53125 seconds. These single-run direct-process measurements include non-disk I/O and background-load effects. They do not establish a speedup or physical write volume.

## Doofus Code packaged P0 process and live timings — 2026-12-17

Three sequential Windows x64 runs of the portable automation helper at source `fed1b7ea`, with Doofus UI `9d71c751`, inspected the offline 1440×900 session fixture. Each sampled direct-process counters every 100 ms on a 16-logical-CPU host. The raw [run 1](../apps/hermes-native/artifacts/agent-ui/chat-edition-process-fed1b7ea-1.json), [run 2](../apps/hermes-native/artifacts/agent-ui/chat-edition-process-fed1b7ea-2.json) and [run 3](../apps/hermes-native/artifacts/agent-ui/chat-edition-process-fed1b7ea-3.json) report durations of 608.251, 608.162 and 608.473 ms. Peak working sets were 92,827,648, 92,762,112 and 93,024,256 bytes. CPU times were 0.46875, 0.5 and 0.5 seconds.

The [live streaming receipt](../apps/hermes-native/artifacts/agent-ui/live-streaming-ui-edit-2026-12-17T21-19-03-978Z.json) measured 3,139.96 ms from send to visible marker, 7.22 ms to preview, 17.27 ms to apply and 9,330.67 ms to stop acknowledgement. The [live widget receipt](../apps/hermes-native/artifacts/agent-ui/live-widget-result-2026-12-17T21-17-29-235Z.json) measured 341.84 ms to install, 493.93 ms to update, 551.59 ms to roll back and 282.33 ms to install a second widget. UI timings include polling and protocol overhead with a real provider in a disposable off-screen profile.

Process I/O includes non-disk transfers and excludes child and GPU memory. These measurements do not establish physical write volume, visible input-to-paint latency, event-loop lag or a speedup against the earlier baseline. Reproduce using the command in the Windows process counters section above with a new output path.


## Native message and physical disk probes — 2026-12-17

The published fed1b7ea portable automation executable was measured on Windows x64 with an isolated off-screen native window. The [message receipt](../apps/hermes-native/artifacts/agent-ui/chat-edition-message-loop-baseline-fed1b7ea.json) records 20 WM_NULL samples at 100 ms intervals, with no timeouts, and 15 UI-loop state round trips. The [disk receipt](../apps/hermes-native/artifacts/agent-ui/chat-edition-disk-baseline-fed1b7ea.json) records physical disk counter deltas during the isolated 1440×900 session inspection and a two-second idle baseline.

Reproduce with python apps/hermes-native/tools/measure_native_message_latency.py --executable <automation.exe> --output <new.json> --samples 20 --loop-samples 15 --interval-ms 100. Run the PowerShell measure_windows_disk_writes.ps1 tool with a new output path, the same executable and the viewport, session fixture and inspect arguments. The disk counters include unrelated processes and delayed writes. WM_NULL includes Windows scheduling, and the UI-loop round trip includes IPC, repaint and snapshot overhead. Neither measures input-to-paint or isolates application loop lag. Windows Performance Recorder DiskIO tracing was denied for this non-administrator session.

### Shared discovery candidate Windows probes — 2026-12-17

The [candidate message receipt](../apps/hermes-native/artifacts/agent-ui/chat-edition-message-candidate-ab5d7e3a.json) records 20 WM_NULL samples without timeouts, p50 0.1161 ms and p95 0.2343 ms. The UI state round-trip p50 was 1.0754 ms and p95 1.6712 ms. The [disk receipt](../apps/hermes-native/artifacts/agent-ui/chat-edition-disk-candidate-ab5d7e3a.json) contains machine-wide physical write deltas for the isolated session inspection. Background activity and scheduling limit comparisons with the earlier baseline. These samples do not establish input-to-paint latency or a speedup.


## Native URNE cycle decisions — 2026-12-18

- Run `python tools/benchmark_architecture_audit.py --output docs/benchmarks/native-urne-cycle-2026-12-18.json`.
- The [receipt](benchmarks/native-urne-cycle-2026-12-18.json) records five
  interleaved samples per implementation on synthetic ordered edges in a debug
  build. Median baseline to candidate was 100 nodes 0.0532 to 0.0173 ms, 500 nodes 0.9711 to 0.0808 ms, 1000 nodes 4.9550 to 0.2263 ms, 2000 nodes 15.3029 to 0.4139 ms.
- The candidate uses an index-order shortcut while accepted edges remain
  forward and falls back to the existing DFS after an accepted backward edge.
  A separate test compares decisions on 512 generated graphs.
- This measures the cycle-decision kernel. Full projection, realistic edge
  distributions, CPU, peak memory and host writes remain unmeasured. No
  production optimization has been adopted.

## Architecture follow-up experiments — 2026-12-18

The [benchmark follow-up](research/architecture-audit-2026-12-17/BENCHMARK_FOLLOWUP.md)
links nine receipts, source revisions, reproduction commands and limitations.
The experiments found two backend correctness issues that were repaired on
main. Test-only caching and graph indexing remain unadopted.

## Doofus Code portable measurements — 2026-12-19

Windows x64, package `092b6d54`, Doofus UI `f9ddc49c`. Three sequential offline 1440x900 session inspections measured 608.992, 609.516 and 609.280 ms. Peak working sets were 91,467,776, 92,008,448 and 91,545,600 bytes. CPU was 0.546875, 0.484375 and 0.5 seconds. Each direct process reported 49,798 write-transfer bytes. Raw [run 1](../apps/hermes-native/artifacts/agent-ui/chat-edition-process-092b6d54-20261219-1.json), [run 2](../apps/hermes-native/artifacts/agent-ui/chat-edition-process-092b6d54-20261219-2.json) and [run 3](../apps/hermes-native/artifacts/agent-ui/chat-edition-process-092b6d54-20261219-3.json) include 100 ms sampling. Transfer counters include non-disk I/O and exclude children and GPU memory.

The [message probe](../apps/hermes-native/artifacts/agent-ui/chat-edition-message-092b6d54-20261219.json) recorded WM_NULL p50 0.1104 ms and p95 0.135 ms with zero timeouts. UI state round-trip p50 was 1.0839 ms and p95 1.9989 ms. The [synthetic input-to-renderer PNG probe](../apps/hermes-native/artifacts/agent-ui/chat-edition-input-render-092b6d54-20261219.json) recorded ten samples, p50 41.59 ms and p95 57.35 ms. It excludes physical display presentation. The [physical disk probe](../apps/hermes-native/artifacts/agent-ui/chat-edition-disk-092b6d54-20261219.json) includes machine-wide background writes and a drain interval. These observations do not establish a performance improvement or a per-process physical write total.
