use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::Path;

type Result<T> = std::result::Result<T, String>;
type Edge = (String, String, String);

fn revision<'a>(value: &'a Value, field: &str) -> Result<&'a str> {
    value
        .as_str()
        .filter(|s| {
            s.len() == 40
                && s.bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        })
        .ok_or_else(|| format!("{field} must be a 40-character lowercase Git revision"))
}

fn version(value: &Value, expected: f64) -> bool {
    value.as_f64() == Some(expected)
}

// Match Python's compact, sorted, UTF-8 JSON encoding used by the v1 baseline.
fn canonical(value: &Value, output: &mut String) -> Result<()> {
    match value {
        Value::Null => output.push_str("null"),
        Value::Bool(b) => output.push_str(if *b { "true" } else { "false" }),
        Value::String(s) => output.push_str(&serde_json::to_string(s).map_err(|e| e.to_string())?),
        Value::Number(n) => {
            let raw = n.to_string();
            if raw.contains(['.', 'e', 'E']) {
                let f = n
                    .as_f64()
                    .filter(|f| f.is_finite())
                    .ok_or("non-finite JSON number")?;
                let repr = format!("{f:?}");
                if let Some((mantissa, exponent)) = repr.split_once('e') {
                    let exponent: i32 = exponent.parse().map_err(|_| "invalid exponent")?;
                    output.push_str(&format!("{mantissa}e{exponent:+03}"));
                } else {
                    output.push_str(&repr);
                }
            } else if raw == "-0" {
                output.push('0');
            } else {
                output.push_str(&raw);
            }
        }
        Value::Array(items) => {
            output.push('[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                canonical(item, output)?;
            }
            output.push(']');
        }
        Value::Object(items) => {
            output.push('{');
            let mut keys: Vec<_> = items.keys().collect();
            keys.sort();
            for (index, key) in keys.into_iter().enumerate() {
                if index > 0 {
                    output.push(',');
                }
                output.push_str(&serde_json::to_string(key).map_err(|e| e.to_string())?);
                output.push(':');
                canonical(&items[key], output)?;
            }
            output.push('}');
        }
    }
    Ok(())
}

fn canonical_string(value: &Value) -> Result<String> {
    let mut result = String::new();
    canonical(value, &mut result)?;
    Ok(result)
}

pub fn projection_sha256(value: &Value) -> Result<String> {
    Ok(format!(
        "{:x}",
        Sha256::digest(canonical_string(value)?.as_bytes())
    ))
}

fn identity<'a>(value: &'a Value, field: &str) -> Result<&'a str> {
    value
        .get(field)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| format!("requires non-empty {field} string"))
}

fn edge_key(value: &Value) -> Result<Edge> {
    Ok((
        identity(value, "source")?.into(),
        identity(value, "target")?.into(),
        identity(value, "type")?.into(),
    ))
}

pub fn validate_projection(value: &Value) -> Result<()> {
    if !value.is_object() || !version(&value["version"], 2.0) {
        return Err("projection.version must be 2".into());
    }
    for field in ["nodes", "edges", "diagnostics"] {
        if !value[field].is_array() {
            return Err(format!("projection.{field} must be an array"));
        }
    }
    if !value["sources"]
        .as_object()
        .is_some_and(|m| m.values().all(Value::is_string))
    {
        return Err("projection.sources must be an object mapping source names to labels".into());
    }
    let mut nodes = BTreeSet::new();
    for node in value["nodes"].as_array().unwrap() {
        let id = identity(node, "id")?;
        if !nodes.insert(id) {
            return Err(format!("duplicate node identity: {id}"));
        }
    }
    let mut edges = BTreeSet::new();
    for edge in value["edges"].as_array().unwrap() {
        let key = edge_key(edge)?;
        if !edges.insert(key.clone()) {
            return Err(format!("duplicate edge identity: {key:?}"));
        }
    }
    canonical_string(value)?;
    Ok(())
}

pub fn make_baseline(projection: &Value, framework_revision: &str) -> Result<Value> {
    validate_projection(projection)?;
    revision(&json!(framework_revision), "framework_revision")?;
    Ok(json!({
        "schema_version": 1, "framework_revision": framework_revision,
        "projection_sha256": projection_sha256(projection)?, "projection": projection
    }))
}

pub fn validate_baseline(value: &Value) -> Result<()> {
    if !value.is_object() || !version(&value["schema_version"], 1.0) {
        return Err("baseline.schema_version must be 1".into());
    }
    revision(&value["framework_revision"], "baseline.framework_revision")?;
    validate_projection(&value["projection"])?;
    if value["projection_sha256"].as_str() != Some(&projection_sha256(&value["projection"])?) {
        return Err("baseline.projection_sha256 does not match its projection".into());
    }
    Ok(())
}

fn node_map(value: &Value) -> Result<BTreeMap<String, &Value>> {
    value["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|node| Ok((identity(node, "id")?.to_owned(), node)))
        .collect()
}

fn edge_map(value: &Value) -> Result<BTreeMap<Edge, &Value>> {
    value["edges"]
        .as_array()
        .unwrap()
        .iter()
        .map(|edge| Ok((edge_key(edge)?, edge)))
        .collect()
}

fn difference<K: Ord + Clone>(
    old: &BTreeMap<K, &Value>,
    new: &BTreeMap<K, &Value>,
) -> Result<(Vec<K>, Vec<K>, Vec<K>)> {
    let added = new
        .keys()
        .filter(|k| !old.contains_key(*k))
        .cloned()
        .collect();
    let removed = old
        .keys()
        .filter(|k| !new.contains_key(*k))
        .cloned()
        .collect();
    let mut changed = Vec::new();
    for (key, old_value) in old {
        if let Some(new_value) = new.get(key) {
            if canonical_string(old_value)? != canonical_string(new_value)? {
                changed.push(key.clone());
            }
        }
    }
    Ok((added, removed, changed))
}

fn edge_identity(key: Edge) -> Value {
    json!({"source": key.0, "target": key.1, "type": key.2})
}

pub fn compare(baseline: &Value, candidate: &Value, candidate_revision: &str) -> Result<Value> {
    validate_baseline(baseline)?;
    validate_projection(candidate)?;
    revision(&json!(candidate_revision), "candidate_revision")?;
    let old = &baseline["projection"];
    let (na, nr, nc) = difference(&node_map(old)?, &node_map(candidate)?)?;
    let (ea, er, ec) = difference(&edge_map(old)?, &edge_map(candidate)?)?;
    let old_hash = projection_sha256(old)?;
    let new_hash = projection_sha256(candidate)?;
    Ok(json!({
        "schema_version": 1, "baseline_revision": baseline["framework_revision"],
        "candidate_revision": candidate_revision, "baseline_projection_sha256": old_hash,
        "candidate_projection_sha256": new_hash, "changed": old_hash != new_hash,
        "nodes": {"added": na, "removed": nr, "changed": nc},
        "edges": {"added": ea.into_iter().map(edge_identity).collect::<Vec<_>>(),
                  "removed": er.into_iter().map(edge_identity).collect::<Vec<_>>(),
                  "changed": ec.into_iter().map(edge_identity).collect::<Vec<_>>()}
    }))
}

pub fn read_json(path: &Path) -> Result<Value> {
    let data = std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    serde_json::from_slice(&data).map_err(|e| format!("cannot parse {}: {e}", path.display()))
}

pub fn write_json(path: &Path, value: &Value) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    let mut temp = tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
    serde_json::to_writer_pretty(&mut temp, value).map_err(|e| e.to_string())?;
    temp.write_all(b"\n")
        .and_then(|_| temp.as_file().sync_all())
        .map_err(|e| e.to_string())?;
    let staged = read_json(temp.path())?;
    if canonical_string(&staged)? != canonical_string(value)? {
        return Err("staged JSON did not round-trip".into());
    }
    temp.persist(path)
        .map_err(|e| format!("cannot replace {}: {e}", path.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn projection(nodes: Value, edges: Value) -> Value {
        json!({"version": 2, "nodes": nodes, "edges": edges, "diagnostics": [], "sources": {}})
    }
    const OLD: &str = "197d1ffdcc18b8667aafbf64718fdc1b94276253";
    const NEW: &str = "7db517938841b55216a5f4fab669d21667cf7c48";

    #[test]
    fn comparison_tracks_stable_identities() {
        let old = projection(
            json!([{"id":"keep","label":"old"},{"id":"gone"}]),
            json!([{"source":"keep","target":"gone","type":"supports","label":"old"}]),
        );
        let new = projection(
            json!([{"id":"keep","label":"new"},{"id":"added"}]),
            json!([{"source":"keep","target":"gone","type":"supports","label":"new"}]),
        );
        let baseline = make_baseline(&old, OLD).unwrap();
        let same = compare(&baseline, &old, NEW).unwrap();
        assert_eq!(same["changed"], false);
        let diff = compare(&baseline, &new, NEW).unwrap();
        assert_eq!(
            diff["nodes"],
            json!({"added":["added"],"removed":["gone"],"changed":["keep"]})
        );
        assert_eq!(
            diff["edges"]["changed"],
            json!([{"source":"keep","target":"gone","type":"supports"}])
        );
        assert_eq!(diff["edges"]["added"], json!([]));
        assert_eq!(diff["edges"]["removed"], json!([]));
        assert_eq!(diff["baseline_revision"], OLD);
        assert_eq!(diff["candidate_revision"], NEW);
        assert_eq!(diff["changed"], true);
    }

    #[test]
    fn reports_sorted_added_and_removed_edges() {
        let old = projection(
            json!([{"id":"a"},{"id":"b"}]),
            json!([{"source":"b","target":"a","type":"old"}]),
        );
        let new = projection(
            json!([{"id":"a"},{"id":"b"}]),
            json!([{"source":"b","target":"a","type":"z"},{"source":"a","target":"b","type":"x"}]),
        );
        let diff = compare(&make_baseline(&old, OLD).unwrap(), &new, NEW).unwrap();
        assert_eq!(
            diff["edges"]["added"],
            json!([
                {"source":"a","target":"b","type":"x"},
                {"source":"b","target":"a","type":"z"}
            ])
        );
        assert_eq!(
            diff["edges"]["removed"],
            json!([{"source":"b","target":"a","type":"old"}])
        );
    }

    #[test]
    fn rejects_duplicates_invalid_shapes_and_tampered_baselines() {
        let duplicate = projection(json!([{"id":"a"},{"id":"a"}]), json!([]));
        assert!(
            validate_projection(&duplicate)
                .unwrap_err()
                .contains("duplicate node")
        );
        let duplicate = projection(
            json!([]),
            json!([{"source":"a","target":"b","type":"t"},{"source":"a","target":"b","type":"t"}]),
        );
        assert!(
            validate_projection(&duplicate)
                .unwrap_err()
                .contains("duplicate edge")
        );
        assert!(validate_projection(&json!({"version":true})).is_err());
        assert!(validate_projection(&projection(json!([{}]), json!([]))).is_err());
        let mut baseline = make_baseline(&projection(json!([]), json!([])), OLD).unwrap();
        baseline["projection_sha256"] = json!("0".repeat(64));
        assert!(validate_baseline(&baseline).is_err());
        assert!(make_baseline(&projection(json!([]), json!([])), "bad").is_err());
    }

    #[test]
    fn canonical_python_numbers_and_unicode() {
        let input: Value =
            serde_json::from_str(r#"{"z":1e-7,"a":[1.0,0.0001,1e16,-0.0,"é\n"]}"#).unwrap();
        assert_eq!(
            canonical_string(&input).unwrap(),
            "{\"a\":[1.0,0.0001,1e+16,-0.0,\"é\\n\"],\"z\":1e-07}"
        );
    }

    #[test]
    fn checked_in_projection_matches_its_published_digest() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../apps/hermes-native/docs/integration/doofusdock-urne-baseline.json");
        let baseline = read_json(&path).unwrap();
        validate_baseline(&baseline).unwrap();
        assert_eq!(
            projection_sha256(&baseline["projection"]).unwrap(),
            baseline["projection_sha256"].as_str().unwrap()
        );
    }

    #[test]
    fn atomic_write_round_trips_and_preserves_previous_on_validation_failure() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("baseline.json");
        let baseline = make_baseline(&projection(json!([{"id":"a"}]), json!([])), OLD).unwrap();
        write_json(&path, &baseline).unwrap();
        assert_eq!(read_json(&path).unwrap(), baseline);
        assert!(make_baseline(&projection(json!([{}]), json!([])), NEW).is_err());
        assert_eq!(read_json(&path).unwrap(), baseline);
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
    }
}
