//! Lossless Design Tokens Community Group (DTCG) 2025.10 interoperability codec (P6).
//!
//! Converts between W3C DTCG 2025.10 nested token JSON (`$type`, `$value`,
//! `{group.token}` aliases) and `doofusdock_core::ThemeValue` maps without
//! altering `ThemeManifest` v3 as the canonical persisted authority.

use crate::{ThemeError, ThemeErrorCode, ThemeMetric, ThemeMetricUnit, ThemeValue};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// Parse a W3C DTCG 2025.10 JSON document into flat dot-delimited `ThemeValue`s.
pub fn dtcg_to_theme_tokens(json: &str) -> Result<BTreeMap<String, ThemeValue>, ThemeError> {
    let root: Value = serde_json::from_str(json)
        .map_err(|e| ThemeError::new(ThemeErrorCode::InvalidJson, e.to_string(), "dtcg"))?;
    let Some(obj) = root.as_object() else {
        return Err(ThemeError::new(
            ThemeErrorCode::InvalidJson,
            "DTCG root must be a JSON object.",
            "dtcg",
        ));
    };
    let mut out = BTreeMap::new();
    walk_dtcg_group(obj, "", None, &mut out, 0)?;
    Ok(out)
}

fn walk_dtcg_group(
    obj: &Map<String, Value>,
    prefix: &str,
    inherited_type: Option<&str>,
    out: &mut BTreeMap<String, ThemeValue>,
    depth: usize,
) -> Result<(), ThemeError> {
    if depth > 32 {
        return Err(ThemeError::new(
            ThemeErrorCode::ResourceLimit,
            "DTCG group nesting exceeds 32 levels.",
            prefix,
        ));
    }
    let group_type = obj.get("$type").and_then(Value::as_str).or(inherited_type);

    if let Some(val) = obj.get("$value") {
        let converted = convert_dtcg_value(val, group_type, prefix)?;
        out.insert(prefix.to_owned(), converted);
        return Ok(());
    }

    for (key, child) in obj {
        if key.starts_with('$') {
            continue;
        }
        let path = if prefix.is_empty() {
            key.clone()
        } else {
            format!("{prefix}.{key}")
        };
        if let Some(child_obj) = child.as_object() {
            walk_dtcg_group(child_obj, &path, group_type, out, depth + 1)?;
        }
    }
    Ok(())
}

fn convert_dtcg_value(
    val: &Value,
    dtcg_type: Option<&str>,
    path: &str,
) -> Result<ThemeValue, ThemeError> {
    if let Some(s) = val.as_str()
        && let Some(alias) = s.strip_prefix('{').and_then(|r| r.strip_suffix('}'))
    {
        return Ok(ThemeValue::Reference(alias.to_owned()));
    }

    match dtcg_type {
        Some("color") => {
            let s = val.as_str().ok_or_else(|| {
                ThemeError::new(
                    ThemeErrorCode::TypeMismatch,
                    "DTCG color $value must be a string.",
                    path,
                )
            })?;
            Ok(ThemeValue::Color(s.to_owned()))
        }
        Some("dimension") => {
            if let Some(obj) = val.as_object() {
                let amount = obj.get("value").and_then(Value::as_f64).ok_or_else(|| {
                    ThemeError::new(
                        ThemeErrorCode::TypeMismatch,
                        "DTCG dimension object requires numeric 'value'.",
                        path,
                    )
                })?;
                let unit = match obj.get("unit").and_then(Value::as_str).unwrap_or("px") {
                    "px" => ThemeMetricUnit::LogicalPx,
                    other => {
                        return Err(ThemeError::new(
                            ThemeErrorCode::TypeMismatch,
                            format!("Unsupported DTCG dimension unit '{other}'."),
                            path,
                        ));
                    }
                };
                Ok(ThemeValue::Metric(ThemeMetric { amount, unit }))
            } else if let Some(s) = val.as_str()
                && let Some(num) = s.strip_suffix("px")
            {
                let amount = num.trim().parse::<f64>().map_err(|_| {
                    ThemeError::new(
                        ThemeErrorCode::TypeMismatch,
                        "Invalid px dimension string.",
                        path,
                    )
                })?;
                Ok(ThemeValue::Metric(ThemeMetric {
                    amount,
                    unit: ThemeMetricUnit::LogicalPx,
                }))
            } else {
                Err(ThemeError::new(
                    ThemeErrorCode::TypeMismatch,
                    "Unsupported DTCG dimension $value.",
                    path,
                ))
            }
        }
        Some("number") => {
            let n = val.as_f64().ok_or_else(|| {
                ThemeError::new(
                    ThemeErrorCode::TypeMismatch,
                    "DTCG number $value must be numeric.",
                    path,
                )
            })?;
            Ok(ThemeValue::Number(n))
        }
        Some("fontFamily") | Some("string") => {
            let s = val.as_str().ok_or_else(|| {
                ThemeError::new(
                    ThemeErrorCode::TypeMismatch,
                    "DTCG string/fontFamily $value must be a string.",
                    path,
                )
            })?;
            Ok(ThemeValue::Text(s.to_owned()))
        }
        _ => match val {
            Value::Number(n) => Ok(ThemeValue::Number(n.as_f64().unwrap_or(0.0))),
            Value::Bool(b) => Ok(ThemeValue::Boolean(*b)),
            Value::String(s) => Ok(ThemeValue::Text(s.clone())),
            _ => Err(ThemeError::new(
                ThemeErrorCode::TypeMismatch,
                "Unsupported DTCG token type or value.",
                path,
            )),
        },
    }
}

/// Export flat dot-delimited `ThemeValue`s into a W3C DTCG 2025.10 nested JSON object.
pub fn theme_tokens_to_dtcg(tokens: &BTreeMap<String, ThemeValue>) -> Result<Value, ThemeError> {
    let mut root = Map::new();
    for (key, value) in tokens {
        let parts: Vec<&str> = key.split('.').collect();
        if parts.iter().any(|p| p.is_empty() || p.starts_with('$')) {
            return Err(ThemeError::new(
                ThemeErrorCode::InvalidIdentifier,
                "Token key cannot contain empty or '$'-prefixed segments for DTCG export.",
                key,
            ));
        }
        let leaf = match value {
            ThemeValue::Color(c) => serde_json::json!({ "$type": "color", "$value": c }),
            ThemeValue::Metric(m) => match m.unit {
                ThemeMetricUnit::LogicalPx => serde_json::json!({
                    "$type": "dimension",
                    "$value": { "value": m.amount, "unit": "px" }
                }),
                ThemeMetricUnit::SourcePx | ThemeMetricUnit::Unitless => {
                    serde_json::json!({ "$type": "number", "$value": m.amount })
                }
            },
            ThemeValue::Number(n) => serde_json::json!({ "$type": "number", "$value": n }),
            ThemeValue::Boolean(b) => serde_json::json!({ "$value": b }),
            ThemeValue::Text(t) => serde_json::json!({ "$type": "string", "$value": t }),
            ThemeValue::Reference(r) => {
                serde_json::json!({ "$value": format!("{{{r}}}") })
            }
            ThemeValue::Asset(a) => serde_json::json!({ "$type": "string", "$value": a }),
        };
        insert_nested(&mut root, &parts, leaf)?;
    }
    Ok(Value::Object(root))
}

fn insert_nested(
    current: &mut Map<String, Value>,
    parts: &[&str],
    leaf: Value,
) -> Result<(), ThemeError> {
    if parts.len() == 1 {
        current.insert(parts[0].to_owned(), leaf);
        return Ok(());
    }
    let entry = current
        .entry(parts[0].to_owned())
        .or_insert_with(|| Value::Object(Map::new()));
    let Some(next) = entry.as_object_mut() else {
        return Err(ThemeError::new(
            ThemeErrorCode::DuplicateIdentifier,
            "DTCG export path collides between group and token.",
            parts[0],
        ));
    };
    insert_nested(next, &parts[1..], leaf)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dtcg_2025_10_roundtrips_colors_dimensions_and_aliases() {
        let dtcg = r##"{
            "color": {
                "$type": "color",
                "bg": { "$value": "#1e1e2e" },
                "selected": { "$value": "{color.bg}" }
            },
            "spacing": {
                "tab": {
                    "$type": "dimension",
                    "inline": { "$value": { "value": 8.0, "unit": "px" } }
                }
            }
        }"##;
        let tokens = dtcg_to_theme_tokens(dtcg).unwrap();
        assert_eq!(
            tokens.get("color.bg"),
            Some(&ThemeValue::Color("#1e1e2e".into()))
        );
        assert_eq!(
            tokens.get("color.selected"),
            Some(&ThemeValue::Reference("color.bg".into()))
        );
        assert_eq!(
            tokens.get("spacing.tab.inline"),
            Some(&ThemeValue::Metric(ThemeMetric {
                amount: 8.0,
                unit: ThemeMetricUnit::LogicalPx
            }))
        );

        let exported = theme_tokens_to_dtcg(&tokens).unwrap();
        let reimported = dtcg_to_theme_tokens(&exported.to_string()).unwrap();
        assert_eq!(tokens, reimported);
    }
}
