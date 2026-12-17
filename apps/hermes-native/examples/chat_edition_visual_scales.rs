//! Capture synthetic Chat Edition layouts at fixed physical size and varied UI scales.
//! Run with --output <new-directory>. No native window or live provider is used.
use hermes_native::app::HermesNativeApp;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

struct Fixture(PathBuf);

impl Fixture {
    fn create(index: usize) -> Result<Self, String> {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|e| e.to_string())?
            .as_nanos();
        let root = std::env::temp_dir()
            .canonicalize()
            .map_err(|e| e.to_string())?;
        let path = root.join(format!(
            "HermesNative-VisualScale-{}-{nonce}-{index}",
            std::process::id()
        ));
        std::fs::create_dir(&path).map_err(|e| e.to_string())?;
        Ok(Self(path))
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let root = std::env::temp_dir().canonicalize().ok();
        let path = self.0.canonicalize().ok();
        if let Some(path) = path
            && path.parent() == root.as_deref()
            && path
                .file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("HermesNative-VisualScale-"))
            && let Err(error) = std::fs::remove_dir_all(path)
        {
            eprintln!("Visual fixture cleanup failed: {error}");
        }
    }
}

fn write_json(path: &Path, value: &Value) -> Result<(), String> {
    let temporary = path.with_extension("json.tmp");
    let bytes = serde_json::to_vec_pretty(value).map_err(|e| e.to_string())?;
    std::fs::write(&temporary, bytes).map_err(|e| e.to_string())?;
    let check = std::fs::read(&temporary).map_err(|e| e.to_string())?;
    let parsed: Value = serde_json::from_slice(&check).map_err(|e| e.to_string())?;
    if &parsed != value {
        return Err("Visual receipt failed validation".into());
    }
    std::fs::rename(temporary, path).map_err(|e| e.to_string())
}

fn run() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if args.len() != 2 || args[0] != "--output" {
        return Err("Usage: chat_edition_visual_scales --output <new-directory>".into());
    }
    let output = PathBuf::from(&args[1]);
    std::fs::create_dir(&output).map_err(|e| format!("Create new output directory: {e}"))?;
    let mut captures = Vec::new();
    for (index, scale) in [1.0_f32, 1.25, 1.5, 2.0].into_iter().enumerate() {
        let fixture = Fixture::create(index)?;
        let mut app = HermesNativeApp::new_for_automation(fixture.0.clone());
        app.load_session_cwd_fixture_for_automation();
        let mut harness = egui_kittest::Harness::builder()
            .with_size(egui::vec2(1672.0 / scale, 941.0 / scale))
            .with_pixels_per_point(scale)
            .with_render_cursor(false)
            .build_ui(|ui| app.draw(ui));
        harness.run_steps(4);
        let actual_scale = harness.ctx.pixels_per_point();
        if (actual_scale - scale).abs() > 0.001 {
            return Err(format!("Requested scale {scale}, got {actual_scale}"));
        }
        let image = harness
            .render()
            .map_err(|e| format!("Render scale {scale}: {e}"))?;
        let name = format!("chat-edition-scale-{}pct.png", (scale * 100.0) as u32);
        let path = output.join(&name);
        let temporary = output.join(format!("{name}.tmp.png"));
        image.save(&temporary).map_err(|e| e.to_string())?;
        let decoded = image::open(&temporary).map_err(|e| e.to_string())?;
        if decoded.width() != 1672 || decoded.height() != 941 {
            return Err(format!(
                "Unexpected image dimensions {}x{}",
                decoded.width(),
                decoded.height()
            ));
        }
        let bytes = std::fs::read(&temporary).map_err(|e| e.to_string())?;
        let hash = format!("{:x}", Sha256::digest(&bytes));
        std::fs::rename(temporary, path).map_err(|e| e.to_string())?;
        captures.push(
            json!({"file":name,"pixels_per_point":actual_scale,"physical_size":[1672,941],
            "logical_size":[1672.0 / scale,941.0 / scale],"sha256":hash}),
        );
    }
    let receipt = json!({"schema_version":1,"kind":"chat_edition_synthetic_scale_captures",
        "fixture":"offline session working-directory fixture","captures":captures,
        "acceptance":"unassessed","limitations":["Headless egui rendering at simulated scale factors.",
        "Physical monitor DPI and operator-approved visual tolerances require separate acceptance."]});
    write_json(&output.join("receipt.json"), &receipt)?;
    println!(
        "{}",
        serde_json::to_string(&receipt).map_err(|e| e.to_string())?
    );
    Ok(())
}

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
