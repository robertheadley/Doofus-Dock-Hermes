//! Strict RFC 6901 JSON Pointer parser, resolver, and mutation helpers for A2UI `@path` bindings.

use crate::a2ui::protocol::{A2uiBoundValue, A2uiError};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

pub const MAX_JSON_POINTER_DEPTH: usize = 32;
pub const MAX_JSON_POINTER_LEN: usize = 512;

/// Parse and unescape an RFC 6901 JSON Pointer (`""` for root or `/seg1/seg2`).
pub fn parse_json_pointer(pointer: &str) -> Result<Vec<String>, A2uiError> {
    if pointer.len() > MAX_JSON_POINTER_LEN {
        return Err(A2uiError::InvalidPointer {
            pointer: pointer.chars().take(64).collect(),
            reason: format!("exceeds {MAX_JSON_POINTER_LEN} bytes"),
        });
    }
    if pointer.is_empty() {
        return Ok(Vec::new());
    }
    if !pointer.starts_with('/') {
        return Err(A2uiError::InvalidPointer {
            pointer: pointer.to_owned(),
            reason: "non-empty RFC 6901 pointer must start with '/'".into(),
        });
    }
    let segments: Vec<&str> = pointer[1..].split('/').collect();
    if segments.len() > MAX_JSON_POINTER_DEPTH {
        return Err(A2uiError::InvalidPointer {
            pointer: pointer.to_owned(),
            reason: format!("depth {} exceeds {MAX_JSON_POINTER_DEPTH}", segments.len()),
        });
    }
    let mut out = Vec::with_capacity(segments.len());
    for seg in segments {
        let mut decoded = String::with_capacity(seg.len());
        let mut chars = seg.chars();
        while let Some(ch) = chars.next() {
            if ch == '~' {
                match chars.next() {
                    Some('0') => decoded.push('~'),
                    Some('1') => decoded.push('/'),
                    Some(other) => {
                        return Err(A2uiError::InvalidPointer {
                            pointer: pointer.to_owned(),
                            reason: format!("invalid escape '~{other}' (only ~0 and ~1 are valid)"),
                        });
                    }
                    None => {
                        return Err(A2uiError::InvalidPointer {
                            pointer: pointer.to_owned(),
                            reason: "dangling '~' escape at end of token".into(),
                        });
                    }
                }
            } else {
                decoded.push(ch);
            }
        }
        out.push(decoded);
    }
    Ok(out)
}

/// Resolve an RFC 6901 pointer against a JSON value without allocation on read.
pub fn resolve_json_pointer<'a>(
    root: &'a Value,
    pointer: &str,
) -> Result<Option<&'a Value>, A2uiError> {
    let tokens = parse_json_pointer(pointer)?;
    let mut current = root;
    for token in tokens {
        match current {
            Value::Object(map) => {
                let Some(next) = map.get(&token) else {
                    return Ok(None);
                };
                current = next;
            }
            Value::Array(items) => {
                let Ok(idx) = parse_array_index(&token, pointer) else {
                    return Ok(None);
                };
                let Some(next) = items.get(idx) else {
                    return Ok(None);
                };
                current = next;
            }
            _ => return Ok(None),
        }
    }
    Ok(Some(current))
}

fn parse_array_index(token: &str, pointer: &str) -> Result<usize, A2uiError> {
    if token.is_empty()
        || (token.len() > 1 && token.starts_with('0'))
        || !token.chars().all(|c| c.is_ascii_digit())
    {
        return Err(A2uiError::InvalidPointer {
            pointer: pointer.to_owned(),
            reason: format!("invalid RFC 6901 array index '{token}'"),
        });
    }
    token
        .parse::<usize>()
        .map_err(|_| A2uiError::InvalidPointer {
            pointer: pointer.to_owned(),
            reason: format!("array index '{token}' overflows usize"),
        })
}

/// Set or append a value at an RFC 6901 pointer, creating intermediate objects when absent.
pub fn apply_json_pointer_set(
    root: &mut Value,
    pointer: &str,
    value: Value,
) -> Result<(), A2uiError> {
    let tokens = parse_json_pointer(pointer)?;
    if tokens.is_empty() {
        *root = value;
        return Ok(());
    }
    let mut current = root;
    for token in &tokens[..tokens.len() - 1] {
        match current {
            Value::Object(map) => {
                current = map
                    .entry(token.clone())
                    .or_insert_with(|| Value::Object(Map::new()));
            }
            Value::Array(items) => {
                let idx = parse_array_index(token, pointer)?;
                current = items
                    .get_mut(idx)
                    .ok_or_else(|| A2uiError::InvalidPointer {
                        pointer: pointer.to_owned(),
                        reason: format!("array index {idx} out of bounds"),
                    })?;
            }
            _ => {
                return Err(A2uiError::InvalidPointer {
                    pointer: pointer.to_owned(),
                    reason: format!("cannot traverse non-container at segment '{token}'"),
                });
            }
        }
    }

    let last = tokens.last().expect("tokens non-empty");
    match current {
        Value::Object(map) => {
            map.insert(last.clone(), value);
            Ok(())
        }
        Value::Array(items) => {
            if last == "-" {
                items.push(value);
                return Ok(());
            }
            let idx = parse_array_index(last, pointer)?;
            if idx < items.len() {
                items[idx] = value;
                Ok(())
            } else if idx == items.len() {
                items.push(value);
                Ok(())
            } else {
                Err(A2uiError::InvalidPointer {
                    pointer: pointer.to_owned(),
                    reason: format!("array index {idx} out of bounds (len {})", items.len()),
                })
            }
        }
        _ => Err(A2uiError::InvalidPointer {
            pointer: pointer.to_owned(),
            reason: format!("cannot assign property '{last}' on scalar value"),
        }),
    }
}

/// Remove a key or array element at an RFC 6901 pointer. Rejects removing the root `""`.
pub fn apply_json_pointer_remove(root: &mut Value, pointer: &str) -> Result<bool, A2uiError> {
    let tokens = parse_json_pointer(pointer)?;
    if tokens.is_empty() {
        return Err(A2uiError::InvalidPointer {
            pointer: pointer.to_owned(),
            reason: "cannot remove root document".into(),
        });
    }
    let mut current = root;
    for token in &tokens[..tokens.len() - 1] {
        match current {
            Value::Object(map) => {
                let Some(next) = map.get_mut(token) else {
                    return Ok(false);
                };
                current = next;
            }
            Value::Array(items) => {
                let idx = parse_array_index(token, pointer)?;
                let Some(next) = items.get_mut(idx) else {
                    return Ok(false);
                };
                current = next;
            }
            _ => return Ok(false),
        }
    }

    let last = tokens.last().expect("tokens non-empty");
    match current {
        Value::Object(map) => Ok(map.remove(last).is_some()),
        Value::Array(items) => {
            let idx = parse_array_index(last, pointer)?;
            if idx < items.len() {
                items.remove(idx);
                Ok(true)
            } else {
                Ok(false)
            }
        }
        _ => Ok(false),
    }
}

/// Evaluate one `A2uiBoundValue` against the current surface JSON data model.
pub fn evaluate_bound_value(
    bound: &A2uiBoundValue,
    data_model: &Value,
) -> Result<Value, A2uiError> {
    match bound {
        A2uiBoundValue::Literal(v) => Ok(v.clone()),
        A2uiBoundValue::Path { path } => Ok(resolve_json_pointer(data_model, path)?
            .cloned()
            .unwrap_or(Value::Null)),
        A2uiBoundValue::Call { function, args } => {
            let mut resolved_args = Map::new();
            for (k, v) in args {
                resolved_args.insert(k.clone(), evaluate_bound_value(v, data_model)?);
            }
            let mut out = Map::new();
            out.insert("@call".into(), Value::String(function.clone()));
            out.insert("args".into(), Value::Object(resolved_args));
            Ok(Value::Object(out))
        }
    }
}

/// Evaluate a map of bound arguments into concrete JSON values.
pub fn evaluate_bound_args(
    args: &BTreeMap<String, A2uiBoundValue>,
    data_model: &Value,
) -> Result<BTreeMap<String, Value>, A2uiError> {
    let mut out = BTreeMap::new();
    for (k, v) in args {
        out.insert(k.clone(), evaluate_bound_value(v, data_model)?);
    }
    Ok(out)
}
