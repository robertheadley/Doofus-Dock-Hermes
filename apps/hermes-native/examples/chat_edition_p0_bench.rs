//! Local P0 diagnostic benchmark. No provider, Gateway, or user profile is used.
//! Run with cargo run --locked -p hermes-native --features agent-automation --example chat_edition_p0_bench.
use egui_kittest::kittest::Queryable;
use hermes_native::app::HermesNativeApp;
use hermes_native::widget_compiler::{WidgetPackageRegistry, validate_generated_widget};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

struct FixtureDirectory(PathBuf);
impl FixtureDirectory {
    fn create() -> Result<Self, String> {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos();
        let root = std::env::temp_dir()
            .canonicalize()
            .map_err(|e| e.to_string())?;
        let path = root.join(format!(
            "HermesNative-P0-Bench-{}-{nonce}",
            std::process::id()
        ));
        std::fs::create_dir(&path).map_err(|e| e.to_string())?;
        Ok(Self(path))
    }
}
impl Drop for FixtureDirectory {
    fn drop(&mut self) {
        let root = std::env::temp_dir().canonicalize().ok();
        let path = self.0.canonicalize().ok();
        if let Some(path) = path
            && path.parent() == root.as_deref()
            && path
                .file_name()
                .and_then(|s| s.to_str())
                .is_some_and(|s| s.starts_with("HermesNative-P0-Bench-"))
        {
            if let Err(e) = std::fs::remove_dir_all(path) {
                eprintln!("benchmark fixture cleanup failed: {e}");
            }
        }
    }
}
fn milliseconds(start: Instant) -> f64 {
    start.elapsed().as_secs_f64() * 1000.0
}
fn summary(mut samples: Vec<f64>) -> Value {
    samples.sort_by(f64::total_cmp);
    let at = |p: f64| samples[((samples.len() as f64 * p).ceil() as usize).saturating_sub(1)];
    json!({"count":samples.len(),"p50_ms":at(0.5),"p95_ms":at(0.95),"max_ms":at(1.0)})
}
fn disk_bytes(path: &Path) -> u64 {
    std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}
fn run() -> Result<Value, String> {
    let overall = Instant::now();
    let fixture = FixtureDirectory::create()?;
    let app_start = Instant::now();
    let mut app = HermesNativeApp::new_for_automation(fixture.0.clone());
    let app_start_ms = milliseconds(app_start);
    app.load_session_cwd_fixture_for_automation();
    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_ui(|ui| app.draw(ui));
    let first = Instant::now();
    harness.run_steps(2);
    let first_frame_ms = milliseconds(first);
    let mut frame = Vec::new();
    for _ in 0..10 {
        harness.step();
    }
    for _ in 0..200 {
        let start = Instant::now();
        harness.step();
        frame.push(milliseconds(start));
    }
    let mut input = Vec::new();
    for _ in 0..20 {
        let start = Instant::now();
        harness.get_by_label("Message composer").click();
        harness.step();
        input.push(milliseconds(start));
    }
    drop(harness);
    drop(app);
    let library = doofusdock_core::discover_doofusdock_a2ui_capability_library()
        .map_err(|e| e.to_string())?;
    let catalog = doofusdock_core::export_doofusdock_a2ui_catalog().map_err(|e| e.to_string())?;
    let mut capability = library
        .capabilities
        .values()
        .find(|c| c.widget_contract().ok().flatten().is_some())
        .cloned()
        .ok_or_else(|| "No canonical widget contract".to_owned())?;
    let mut contract = capability
        .widget_contract()?
        .ok_or_else(|| "Missing widget contract".to_owned())?;
    capability.id = "user.widget.benchmark".into();
    capability.version = "1.0.0".into();
    capability.name = "Benchmark widget".into();
    capability.provides.clear();
    capability.requires.clear();
    capability.implementations.clear();
    capability.evidence.clear();
    capability.provenance = None;
    capability.contracts.required_operations.clear();
    contract.capability_id = capability.id.clone();
    contract.version = capability.version.clone();
    contract.events.clear();
    contract.interactions.clear();
    contract.renderers.clear();
    contract.maturity = doofusdock_core::ucm::WidgetImplementationMaturity::Declared;
    capability.set_widget_contract(&contract)?;
    let package = json!({"schema_version":1,"capability":capability,"surface":{
        "schema_version":1,"protocol_version":catalog.protocol_version,"catalog_sha256":catalog.catalog_sha256,
        "surface_id":"benchmark_surface","title":"Benchmark widget","catalog_ids":["basic_catalog"],
        "root_id":"root","components":[{"id":"root","catalog_id":"basic_catalog","component_type":"Column","props":{},"children":[]}],
        "data_model":{},"permissions":[]
    }});
    let mut registry = WidgetPackageRegistry::open(&fixture.0, library, catalog)?;
    let initial_bytes = disk_bytes(registry.database_path());
    let mut install = Vec::new();
    let mut update = Vec::new();
    let mut rollback = Vec::new();
    let mut sizes = Vec::new();
    for i in 0..10 {
        let mut current = package.clone();
        let id = format!("user.widget.benchmark{i}");
        let mut cap: doofusdock_core::ucm::CapabilitySpec =
            serde_json::from_value(current["capability"].clone()).map_err(|e| e.to_string())?;
        let mut widget = cap
            .widget_contract()?
            .ok_or_else(|| "Missing benchmark contract".to_owned())?;
        cap.id = id.clone();
        widget.capability_id = id.clone();
        cap.set_widget_contract(&widget)?;
        current["capability"] = serde_json::to_value(&cap).map_err(|e| e.to_string())?;
        let candidate = validate_generated_widget(
            &current.to_string(),
            &registry.library()?,
            registry.catalog(),
        )?;
        let start = Instant::now();
        let installed = registry.install_at_revision(&candidate, registry.revision()?)?;
        install.push(milliseconds(start));
        cap.version = "1.0.1".into();
        widget.version = cap.version.clone();
        cap.set_widget_contract(&widget)?;
        current["capability"] = serde_json::to_value(cap).map_err(|e| e.to_string())?;
        current["surface"]["title"] = json!("Updated benchmark widget");
        let candidate = registry.validate_candidate_json(&current.to_string())?;
        let start = Instant::now();
        let updated = registry.update_at_revision(&candidate, installed.registry_revision)?;
        update.push(milliseconds(start));
        let start = Instant::now();
        let restored = registry.rollback_at_revision(&id, updated.registry_revision)?;
        rollback.push(milliseconds(start));
        if restored.version != "1.0.0" {
            return Err("Rollback did not restore initial version".into());
        }
        sizes.push(disk_bytes(registry.database_path()));
    }
    Ok(json!({
        "schema_version":1,"kind":"chat_edition_p0_local_benchmark","mode":"debug headless egui, local SQLite",
        "viewport":[1440,900],"app_construct_ms":app_start_ms,"first_two_frames_ms":first_frame_ms,
        "frame":summary(frame),"composer_click_and_frame":summary(input),
        "install":summary(install),"update":summary(update),"rollback":summary(rollback),
        "database_bytes_before":initial_bytes,"database_bytes_after_each_cycle":sizes,
        "job_duration_ms":milliseconds(overall),
        "limitations":["Synthetic offline session, no screen presentation or OS input latency",
          "SQLite file sizes are not physical write-byte counts","Debug build and background load affect timings",
          "Live streaming and process resources are measured separately"]
    }))
}
fn main() {
    match run() {
        Ok(value) => println!(
            "{}",
            serde_json::to_string_pretty(&value).expect("serialize benchmark")
        ),
        Err(error) => {
            eprintln!("P0 benchmark failed: {error}");
            std::process::exit(1);
        }
    }
}
