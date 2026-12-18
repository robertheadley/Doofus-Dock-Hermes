//! Test-only experiment for AUD-20. No cache is used by the production compiler.
use super::*;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

struct Fixture(PathBuf);

impl Fixture {
    fn new(tasks: usize) -> Self {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "doofus-prompt-bench-{}-{nonce}",
            std::process::id()
        ));
        std::fs::create_dir_all(root.join(".doofus")).unwrap();
        let fixture = Self(root);
        let mut rows = vec![json!({"task_id":"task-a","state":"planned",
            "objective":"Verify the workflow","dependencies":[],"verification_evidence":[]})];
        for i in 1..tasks {
            rows.push(json!({"task_id":format!("task-{i}"),"state":"planned",
                "objective":"Check a related workflow","dependencies":[],"verification_evidence":[]}));
        }
        fixture.write(&json!({"schema_version":1,"revision":7,"tasks":rows}));
        fixture
    }

    fn write(&self, ledger: &Value) {
        std::fs::write(self.0.join(".doofus/task-ledger.json"), ledger.to_string()).unwrap();
    }

    fn ledger(&self) -> Value {
        serde_json::from_slice(&std::fs::read(self.0.join(".doofus/task-ledger.json")).unwrap())
            .unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn request(count: usize, family: &str) -> Vec<u8> {
    let requirements: Vec<_> = (0..count)
        .map(|i| {
            json!({
                "id":format!("REQ-{i}"),"text":"Verify the exact behavior",
                "verification_method":"automated test","mandatory":true
            })
        })
        .collect();
    serde_json::to_vec(&json!({"schema_version":1,"task_id":"task-a",
        "expected_ledger_revision":7,"model_family":family,"requirements":requirements}))
    .unwrap()
}

fn full(root: &Path, request: &[u8]) -> Result<Vec<u8>, &'static str> {
    let mut out = Vec::new();
    run(root, request, &mut out)?;
    Ok(out)
}

// This deliberately reads the complete ledger on every lookup. It models a
// conservative content-keyed cache for an immutable test fixture. A production
// design also needs atomic file snapshots, path validation and bounded reads.
#[derive(Default)]
struct Cache(Option<([u8; 32], Vec<u8>)>);

impl Cache {
    fn call(
        &mut self,
        root: &Path,
        request: &[u8],
        policy: &[u8],
    ) -> Result<Vec<u8>, &'static str> {
        let ledger = std::fs::read(root.join(".doofus/task-ledger.json"))
            .map_err(|_| "could not read benchmark ledger")?;
        let mut hash = Sha256::new();
        for part in [
            b"doofus-prompt-benchmark-v1".as_slice(),
            POLICY.as_bytes(),
            UI_POLICY.as_bytes(),
            policy,
            request,
            &ledger,
        ] {
            hash.update((part.len() as u64).to_le_bytes());
            hash.update(part);
        }
        let key: [u8; 32] = hash.finalize().into();
        if let Some((stored, output)) = &self.0 {
            if *stored == key {
                return Ok(output.clone());
            }
        }
        let output = full(root, request)?;
        self.0 = Some((key, output.clone()));
        Ok(output)
    }
}

#[test]
fn cache_matches_full_and_invalidates_changed_inputs() {
    let f = Fixture::new(2);
    let mut cache = Cache::default();
    let a = request(1, "chatgpt");
    let b = request(2, "gemini");
    for input in [&a, &a, &b, &a] {
        assert_eq!(cache.call(&f.0, input, b"policy-1"), full(&f.0, input));
    }
    let previous = full(&f.0, &a).unwrap();
    let mut ledger = f.ledger();
    ledger["tasks"][0]["objective"] = json!("Changed without a revision bump");
    f.write(&ledger);
    let changed = cache.call(&f.0, &a, b"policy-1").unwrap();
    assert_ne!(previous, changed);
    assert_eq!(Ok(changed), full(&f.0, &a));
    assert_eq!(cache.call(&f.0, &a, b"policy-2"), full(&f.0, &a));
    ledger["revision"] = json!(8);
    f.write(&ledger);
    assert_eq!(cache.call(&f.0, &a, b"policy-2"), full(&f.0, &a));
    assert!(full(&f.0, &a).is_err());
}

fn sample(mut work: impl FnMut(), count: usize) -> f64 {
    let start = Instant::now();
    for _ in 0..count {
        work();
    }
    start.elapsed().as_secs_f64() * 1000.0 / count as f64
}

fn summary(mut values: Vec<f64>) -> Value {
    values.sort_by(f64::total_cmp);
    json!({"median_ms_per_call":values[values.len()/2],"samples_ms_per_call":values})
}

#[test]
#[ignore = "bounded synthetic benchmark; run explicitly"]
fn measure_prompt_reuse() {
    let mut cases = Vec::new();
    for (tasks, requirements) in [(2, 1), (100, 16), (500, 32)] {
        let f = Fixture::new(tasks);
        let a = request(requirements, "chatgpt");
        let b = request(requirements, "gemini");
        for mode in ["hit", "alternating_miss"] {
            let mut cache = Cache::default();
            assert_eq!(cache.call(&f.0, &a, b"v1"), full(&f.0, &a));
            assert_eq!(cache.call(&f.0, &b, b"v1"), full(&f.0, &b));
            let mut baseline = Vec::new();
            let mut candidate = Vec::new();
            let mut base_index = 0usize;
            let mut cache_index = 0usize;
            for round in 0..7 {
                let mut base = || {
                    let input = if mode == "hit" || base_index % 2 == 0 {
                        &a
                    } else {
                        &b
                    };
                    base_index += 1;
                    std::hint::black_box(full(&f.0, input).unwrap());
                };
                let mut cached = || {
                    let input = if mode == "hit" || cache_index % 2 == 0 {
                        &a
                    } else {
                        &b
                    };
                    cache_index += 1;
                    std::hint::black_box(cache.call(&f.0, input, b"v1").unwrap());
                };
                let calls = 10;
                if round % 2 == 0 {
                    let x = sample(&mut base, calls);
                    let y = sample(&mut cached, calls);
                    if round >= 2 {
                        baseline.push(x);
                        candidate.push(y);
                    }
                } else {
                    let y = sample(&mut cached, calls);
                    let x = sample(&mut base, calls);
                    if round >= 2 {
                        baseline.push(x);
                        candidate.push(y);
                    }
                }
            }
            cases.push(
                json!({"ledger_tasks":tasks,"requirements":requirements,"mode":mode,
                "calls_per_sample":10,"warmup_samples":2,
                "full":summary(baseline),"content_keyed":summary(candidate)}),
            );
        }
    }
    println!(
        "AUDIT_PROMPT_BENCH={}",
        json!({"schema_version":1,"cases":cases,
        "method":"Debug test build, alternating order, 2 warmup and 5 timed batches of 10 calls. Full wire compile and serialization versus a one-entry cache that hashes full ledger and request.",
        "limitations":["Synthetic stable files in OS temp directory; no concurrent writers.",
            "Cache snapshot and path safety require production design.",
            "No memory, CPU or physical write counters measured."]})
    );
}
