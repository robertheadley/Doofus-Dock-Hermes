# Benchmarks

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
