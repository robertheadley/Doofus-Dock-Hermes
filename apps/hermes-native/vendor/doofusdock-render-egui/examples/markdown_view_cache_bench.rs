#[cfg(feature = "markdown-rushdown")]
use doofusdock_core::parse_markdown_rushdown;
#[cfg(feature = "markdown-rushdown")]
use doofusdock_render_egui::a2ui_renderer::render_a2ui_surface;
#[cfg(feature = "markdown-rushdown")]
use doofusdock_render_egui::semantic_content_renderer::render_semantic_content;
#[cfg(feature = "markdown-rushdown")]
use std::time::Duration;

#[cfg(feature = "markdown-rushdown")]
fn main() {
    use std::time::Instant;

    const WARMUP: usize = 50;
    const SAMPLES: usize = 500;

    let process_start = Instant::now();
    let source = (0..24)
        .map(|index| {
            format!(
                "## Section {index}\n\nThis is *emphasized* and **strong**, with `code` and [a link](https://example.invalid/{index}).\n\n"
            )
        })
        .collect::<String>();
    let surface = markdown_surface(&source);
    let setup_duration = process_start.elapsed();

    let baseline_context = egui::Context::default();
    let baseline_start = Instant::now();
    for _ in 0..WARMUP {
        parse_and_render(&baseline_context, &source);
    }
    let mut baseline_samples = Vec::with_capacity(SAMPLES);
    for _ in 0..SAMPLES {
        let start = Instant::now();
        parse_and_render(&baseline_context, &source);
        baseline_samples.push(start.elapsed());
    }
    let baseline_job = baseline_start.elapsed();

    let cached_context = egui::Context::default();
    let cached_start = Instant::now();
    for _ in 0..WARMUP {
        render_cached(&cached_context, &surface);
    }
    let mut cached_samples = Vec::with_capacity(SAMPLES);
    for _ in 0..SAMPLES {
        let start = Instant::now();
        render_cached(&cached_context, &surface);
        cached_samples.push(start.elapsed());
    }
    let cached_job = cached_start.elapsed();

    print_summary(
        "parse_and_render_each_frame",
        &mut baseline_samples,
        baseline_job,
    );
    print_summary("cached_a2ui_markdownview", &mut cached_samples, cached_job);
    println!("setup_ms={:.3}", setup_duration.as_secs_f64() * 1_000.0);
    println!("source_bytes={}", source.len());
    println!("samples={SAMPLES} warmup={WARMUP}");
    println!("working_set_cpu=not_measured event_loop_lag=not_applicable_headless");
}

#[cfg(feature = "markdown-rushdown")]
fn markdown_surface(source: &str) -> doofusdock_core::A2uiSurfaceState {
    use doofusdock_core::{A2uiSurfaceAdapter, export_doofusdock_a2ui_catalog};
    use serde_json::json;

    let catalog = export_doofusdock_a2ui_catalog().unwrap();
    let mut adapter = A2uiSurfaceAdapter::new(catalog, vec![]).unwrap();
    let stream = [
        json!({
            "type": "createSurface",
            "version": "1.0",
            "surface_id": "markdown_bench",
            "title": "Markdown benchmark",
            "catalog_ids": ["basic_catalog", "doofusdock_catalog"],
            "placement": { "mode": "docked" }
        })
        .to_string(),
        json!({
            "type": "updateComponents",
            "surface_id": "markdown_bench",
            "root_id": "markdown",
            "components": [{
                "id": "markdown",
                "catalog_id": "doofusdock_catalog",
                "component_type": "MarkdownView",
                "props": { "markdown": source }
            }]
        })
        .to_string(),
    ]
    .join("\n");
    adapter.apply_jsonl_stream(&stream, None).unwrap();
    adapter.surface("markdown_bench").unwrap().clone()
}

#[cfg(feature = "markdown-rushdown")]
fn parse_and_render(context: &egui::Context, source: &str) {
    let mut output = context.run_ui(raw_input(), |ui| {
        let document = parse_markdown_rushdown("markdown-bench", source).unwrap();
        render_semantic_content(ui, &document).unwrap();
    });
    output.textures_delta.clear();
}

#[cfg(feature = "markdown-rushdown")]
fn render_cached(context: &egui::Context, surface: &doofusdock_core::A2uiSurfaceState) {
    let mut output = context.run_ui(raw_input(), |ui| {
        render_a2ui_surface(ui, surface, None, None);
    });
    output.textures_delta.clear();
}

#[cfg(feature = "markdown-rushdown")]
fn raw_input() -> egui::RawInput {
    egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1024.0, 768.0),
        )),
        ..Default::default()
    }
}

#[cfg(feature = "markdown-rushdown")]
fn print_summary(name: &str, samples: &mut [Duration], job: Duration) {
    samples.sort_unstable();
    let p50 = samples[samples.len() / 2].as_secs_f64() * 1_000_000.0;
    let p95 =
        samples[(samples.len() * 95).div_ceil(100).saturating_sub(1)].as_secs_f64() * 1_000_000.0;
    println!(
        "{name} p50_us={p50:.2} p95_us={p95:.2} job_ms={:.3}",
        job.as_secs_f64() * 1_000.0
    );
}

#[cfg(not(feature = "markdown-rushdown"))]
fn main() {
    eprintln!("enable --features markdown-rushdown to run this benchmark");
}
