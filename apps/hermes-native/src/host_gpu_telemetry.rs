use std::{
    collections::VecDeque,
    process::{Command, Stdio},
    sync::mpsc::{self, Receiver, Sender},
    thread,
    time::{Duration, Instant},
};

const SAMPLE_INTERVAL: Duration = Duration::from_secs(5);
const STALE_AFTER: Duration = Duration::from_secs(15);
const PROBE_TIMEOUT: Duration = Duration::from_secs(2);
const MAX_OUTPUT_BYTES: usize = 8 * 1024;
const MAX_HISTORY_SAMPLES: usize = 60;
const QUERY: &str = "--query-gpu=uuid,utilization.gpu,memory.free,memory.total,name";
pub const HOST_WIDGET_DATA_KEY: &str = "_host";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GpuSample {
    pub uuid: String,
    pub utilization_percent: u8,
    pub memory_free_mib: u64,
    pub memory_total_mib: u64,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GpuTelemetryState {
    Checking,
    Available {
        sample: GpuSample,
        stale: bool,
        history: Vec<u8>,
    },
    Unavailable(String),
}

/// Build the reserved, read-only runtime namespace exposed to an installed widget.
pub fn widget_runtime_data_model(state: &GpuTelemetryState) -> serde_json::Value {
    use serde_json::json;

    let gpu = match state {
        GpuTelemetryState::Checking => json!({
            "available": false,
            "stale": false,
            "status": "Checking NVIDIA driver"
        }),
        GpuTelemetryState::Unavailable(_) => json!({
            "available": false,
            "stale": false,
            "status": "GPU telemetry unavailable"
        }),
        GpuTelemetryState::Available {
            sample,
            stale,
            history,
        } => json!({
            "available": true,
            "stale": stale,
            "status": if *stale { "Stale NVIDIA driver sample" } else { "Live NVIDIA driver sample" },
            "name": sample.name,
            "utilization_percent": sample.utilization_percent,
            "utilization_history": history,
            "memory_free_mib": sample.memory_free_mib,
            "memory_total_mib": sample.memory_total_mib
        }),
    };
    json!({"gpu": gpu})
}

/// Return an interaction model with host-owned runtime values removed.
pub fn persistent_widget_data_model(model: &serde_json::Value) -> serde_json::Value {
    let mut persistent = model.clone();
    if let Some(object) = persistent.as_object_mut() {
        object.remove(HOST_WIDGET_DATA_KEY);
    }
    persistent
}

/// Host telemetry is read-only; widgets cannot write into its reserved JSON Pointer root.
pub fn is_host_widget_data_path(path: &str) -> bool {
    path.strip_prefix('/')
        .is_some_and(|rest| rest == HOST_WIDGET_DATA_KEY || rest.starts_with("_host/"))
}

pub struct HostGpuTelemetry {
    sender: Sender<Result<GpuSample, String>>,
    receiver: Receiver<Result<GpuSample, String>>,
    current: Option<(GpuSample, Instant)>,
    history: VecDeque<u8>,
    error: Option<String>,
    next_probe: Instant,
    in_flight: bool,
}

impl Default for HostGpuTelemetry {
    fn default() -> Self {
        let (sender, receiver) = mpsc::channel();
        Self {
            sender,
            receiver,
            current: None,
            history: VecDeque::with_capacity(MAX_HISTORY_SAMPLES),
            error: None,
            next_probe: Instant::now(),
            in_flight: false,
        }
    }
}

impl HostGpuTelemetry {
    /// Start a bounded, read-only NVIDIA telemetry probe off the UI thread.
    pub fn poll(&mut self, ctx: &egui::Context) -> GpuTelemetryState {
        while let Ok(result) = self.receiver.try_recv() {
            self.in_flight = false;
            match result {
                Ok(sample) => {
                    if self
                        .current
                        .as_ref()
                        .is_some_and(|(previous, _)| previous.uuid != sample.uuid)
                    {
                        self.history.clear();
                    }
                    if self.history.len() == MAX_HISTORY_SAMPLES {
                        self.history.pop_front();
                    }
                    self.history.push_back(sample.utilization_percent);
                    self.current = Some((sample, Instant::now()));
                    self.error = None;
                }
                Err(error) => self.error = Some(error),
            }
        }

        let now = Instant::now();
        if !self.in_flight && now >= self.next_probe {
            self.in_flight = true;
            self.next_probe = now + SAMPLE_INTERVAL;
            let sender = self.sender.clone();
            let repaint = ctx.clone();
            thread::spawn(move || {
                let result = query_gpu();
                let _ = sender.send(result);
                repaint.request_repaint();
            });
        }
        ctx.request_repaint_after(SAMPLE_INTERVAL);

        if let Some((sample, sampled_at)) = &self.current {
            GpuTelemetryState::Available {
                sample: sample.clone(),
                stale: now.duration_since(*sampled_at) > STALE_AFTER,
                history: self.history.iter().copied().collect(),
            }
        } else if let Some(error) = &self.error {
            GpuTelemetryState::Unavailable(error.clone())
        } else {
            GpuTelemetryState::Checking
        }
    }
}

fn query_gpu() -> Result<GpuSample, String> {
    let executable = nvidia_smi_path().ok_or_else(|| "nvidia-smi was not found".to_owned())?;
    let mut command = Command::new(executable);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    let mut child = command
        .args([QUERY, "--format=csv,noheader,nounits"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("could not start nvidia-smi: {error}"))?;
    let started = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let output = child
                    .wait_with_output()
                    .map_err(|error| format!("could not read nvidia-smi output: {error}"))?;
                if !status.success() {
                    return Err(format!("nvidia-smi exited with {status}"));
                }
                if output.stdout.len() > MAX_OUTPUT_BYTES {
                    return Err("nvidia-smi output exceeded 8 KiB".into());
                }
                let stdout = String::from_utf8(output.stdout)
                    .map_err(|_| "nvidia-smi output was not UTF-8".to_owned())?;
                return parse_nvidia_smi_csv(&stdout);
            }
            Ok(None) if started.elapsed() <= PROBE_TIMEOUT => {
                thread::sleep(Duration::from_millis(25));
            }
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err("nvidia-smi probe timed out after 2 seconds".into());
            }
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("could not query nvidia-smi process: {error}"));
            }
        }
    }
}

#[cfg(windows)]
fn nvidia_smi_path() -> Option<std::path::PathBuf> {
    let mut candidates = Vec::with_capacity(2);
    if let Some(windows) = std::env::var_os("WINDIR") {
        candidates.push(std::path::PathBuf::from(windows).join("System32/nvidia-smi.exe"));
    }
    if let Some(program_files) = std::env::var_os("ProgramFiles") {
        candidates.push(
            std::path::PathBuf::from(program_files).join("NVIDIA Corporation/NVSMI/nvidia-smi.exe"),
        );
    }
    candidates.into_iter().find(|path| path.is_file())
}

#[cfg(target_os = "linux")]
fn nvidia_smi_path() -> Option<std::path::PathBuf> {
    [
        std::path::PathBuf::from("/usr/bin/nvidia-smi"),
        std::path::PathBuf::from("/usr/local/bin/nvidia-smi"),
    ]
    .into_iter()
    .find(|path| path.is_file())
}

#[cfg(all(not(windows), not(target_os = "linux")))]
fn nvidia_smi_path() -> Option<std::path::PathBuf> {
    None
}

fn parse_nvidia_smi_csv(output: &str) -> Result<GpuSample, String> {
    if output.len() > MAX_OUTPUT_BYTES {
        return Err("nvidia-smi output exceeded 8 KiB".into());
    }
    let mut rows = output.lines().filter(|line| !line.trim().is_empty());
    let first = rows
        .next()
        .ok_or_else(|| "nvidia-smi returned no GPU rows".to_owned())?;
    if rows.next().is_some() {
        return Err("nvidia-smi returned more than one GPU; selection is not configured".into());
    }
    let fields = split_csv_fields(first)?;
    if fields.len() != 5 {
        return Err("nvidia-smi returned an unexpected telemetry row".into());
    }
    let uuid = fields[0].trim();
    let utilization_percent = fields[1]
        .trim()
        .parse::<u8>()
        .map_err(|_| "GPU utilization is unavailable".to_owned())?;
    let memory_free_mib = fields[2]
        .trim()
        .parse::<u64>()
        .map_err(|_| "GPU free memory is unavailable".to_owned())?;
    let memory_total_mib = fields[3]
        .trim()
        .parse::<u64>()
        .map_err(|_| "GPU total memory is unavailable".to_owned())?;
    let name = fields[4].trim().trim_matches('"').trim().to_owned();
    if !uuid.starts_with("GPU-")
        || uuid.len() > 128
        || utilization_percent > 100
        || memory_total_mib == 0
        || memory_free_mib > memory_total_mib
        || name.is_empty()
        || name.len() > 128
        || name.chars().any(char::is_control)
    {
        return Err("nvidia-smi returned invalid or out-of-range telemetry".into());
    }
    Ok(GpuSample {
        uuid: uuid.to_owned(),
        utilization_percent,
        memory_free_mib,
        memory_total_mib,
        name,
    })
}

fn split_csv_fields(line: &str) -> Result<Vec<String>, String> {
    let mut fields = Vec::with_capacity(5);
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '"' if quoted && chars.peek() == Some(&'"') => {
                field.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            ',' if !quoted => {
                fields.push(std::mem::take(&mut field));
            }
            _ => field.push(ch),
        }
    }
    if quoted {
        return Err("nvidia-smi returned malformed quoted CSV".into());
    }
    fields.push(field);
    Ok(fields)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_realistic_single_gpu_reading_without_inventing_values() {
        let sample =
            parse_nvidia_smi_csv("GPU-abcd1234, 17, 15122, 16376, NVIDIA GeForce RTX 4080 SUPER\n")
                .unwrap();
        assert_eq!(sample.uuid, "GPU-abcd1234");
        assert_eq!(sample.utilization_percent, 17);
        assert_eq!(sample.memory_free_mib, 15122);
        assert_eq!(sample.memory_total_mib, 16376);
        assert_eq!(sample.name, "NVIDIA GeForce RTX 4080 SUPER");
    }

    #[test]
    fn preserves_quoted_names_with_commas() {
        let sample =
            parse_nvidia_smi_csv("GPU-abcd1234, 1, 8000, 16000, \"NVIDIA, Custom Edition\"\n")
                .unwrap();
        assert_eq!(sample.name, "NVIDIA, Custom Edition");
    }

    #[test]
    fn reports_unavailable_or_invalid_metrics_without_defaults() {
        assert_eq!(
            parse_nvidia_smi_csv("").unwrap_err(),
            "nvidia-smi returned no GPU rows"
        );
        assert_eq!(
            parse_nvidia_smi_csv("GPU-abcd1234, N/A, 8000, 16000, NVIDIA GPU\n").unwrap_err(),
            "GPU utilization is unavailable"
        );
        assert!(parse_nvidia_smi_csv("GPU-abcd1234, 101, 8000, 16000, NVIDIA GPU\n").is_err());
        assert!(parse_nvidia_smi_csv("GPU-abcd1234, 1, 17000, 16000, NVIDIA GPU\n").is_err());
    }

    #[test]
    fn rejects_multiple_devices_until_the_user_can_choose_one() {
        let output =
            "GPU-abcd1234, 1, 8000, 16000, NVIDIA GPU\nGPU-efgh5678, 2, 7000, 16000, NVIDIA GPU\n";
        assert_eq!(
            parse_nvidia_smi_csv(output).unwrap_err(),
            "nvidia-smi returned more than one GPU; selection is not configured"
        );
    }

    #[test]
    fn widget_runtime_namespace_is_typed_transient_and_marks_stale_data() {
        let sample = GpuSample {
            uuid: "GPU-test".into(),
            utilization_percent: 42,
            memory_free_mib: 8192,
            memory_total_mib: 16384,
            name: "NVIDIA Test Adapter".into(),
        };
        let live = widget_runtime_data_model(&GpuTelemetryState::Available {
            sample: sample.clone(),
            stale: false,
            history: vec![21, 42],
        });
        assert_eq!(live["gpu"]["available"], true);
        assert_eq!(live["gpu"]["utilization_percent"], 42);
        assert_eq!(live["gpu"]["memory_free_mib"], 8192);
        assert_eq!(
            live["gpu"]["utilization_history"],
            serde_json::json!([21, 42])
        );
        assert_eq!(live["gpu"]["status"], "Live NVIDIA driver sample");

        let stale = widget_runtime_data_model(&GpuTelemetryState::Available {
            sample,
            stale: true,
            history: vec![21, 42],
        });
        assert_eq!(stale["gpu"]["stale"], true);
        assert_eq!(stale["gpu"]["status"], "Stale NVIDIA driver sample");

        let unavailable = widget_runtime_data_model(&GpuTelemetryState::Unavailable(
            "private process detail".into(),
        ));
        assert_eq!(unavailable["gpu"]["available"], false);
        assert!(unavailable["gpu"].get("utilization_percent").is_none());
        assert!(!unavailable.to_string().contains("private process detail"));
    }

    #[test]
    fn history_is_bounded_and_resets_when_the_gpu_changes() {
        let mut telemetry = HostGpuTelemetry::default();
        telemetry.next_probe = Instant::now() + Duration::from_secs(60);
        let ctx = egui::Context::default();
        for value in 0..=MAX_HISTORY_SAMPLES {
            telemetry
                .sender
                .send(Ok(GpuSample {
                    uuid: "GPU-first".into(),
                    utilization_percent: (value % 101) as u8,
                    memory_free_mib: 10,
                    memory_total_mib: 20,
                    name: "Test GPU".into(),
                }))
                .expect("send fixture");
        }
        let GpuTelemetryState::Available { history, .. } = telemetry.poll(&ctx) else {
            panic!("expected a sample");
        };
        assert_eq!(history.len(), MAX_HISTORY_SAMPLES);
        assert_eq!(history[0], 1);
        telemetry
            .sender
            .send(Ok(GpuSample {
                uuid: "GPU-second".into(),
                utilization_percent: 7,
                memory_free_mib: 10,
                memory_total_mib: 20,
                name: "Second test GPU".into(),
            }))
            .expect("send second GPU fixture");
        let GpuTelemetryState::Available { history, .. } = telemetry.poll(&ctx) else {
            panic!("expected the second GPU");
        };
        assert_eq!(history, vec![7]);
    }

    #[test]
    fn host_widget_values_are_removed_before_profile_persistence_and_cannot_be_patched() {
        let current = serde_json::json!({
            "enabled": true,
            "_host": {"gpu": {"utilization_percent": 99}}
        });
        assert_eq!(
            persistent_widget_data_model(&current),
            serde_json::json!({"enabled": true})
        );
        assert!(is_host_widget_data_path("/_host"));
        assert!(is_host_widget_data_path("/_host/gpu/utilization_percent"));
        assert!(!is_host_widget_data_path("/enabled"));
        assert!(!is_host_widget_data_path("/_hostile/gpu"));
    }
}
