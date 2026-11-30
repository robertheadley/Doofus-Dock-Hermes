//! Incremental chunked A2UI v1.0 JSONL stream parser and pure bounded local formula evaluator.

use crate::a2ui::pointer::resolve_json_pointer;
use crate::a2ui::protocol::{
    A2uiError, A2uiMessage, MAX_A2UI_LINE_BYTES, MAX_A2UI_STREAM_MESSAGES, parse_a2ui_jsonl_line,
};
use serde_json::{Number, Value};

pub const MAX_FORMULA_LEN: usize = 2048;
pub const MAX_FORMULA_DEPTH: usize = 16;

/// Incremental line-framed parser for streamed A2UI v1.0 JSONL chunks.
///
/// Enforces `MAX_A2UI_LINE_BYTES` before buffering unbounded partial lines and
/// `MAX_A2UI_STREAM_MESSAGES` across the lifetime of the parser.
#[derive(Clone, Debug, Default)]
pub struct A2uiIncrementalStreamParser {
    buffer: String,
    messages_parsed: usize,
    line_number: usize,
}

impl A2uiIncrementalStreamParser {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn messages_parsed(&self) -> usize {
        self.messages_parsed
    }

    pub fn buffered_bytes(&self) -> usize {
        self.buffer.len()
    }

    /// Push a raw UTF-8 stream chunk and return every complete validated `A2uiMessage`
    /// framed so far. Incomplete trailing lines remain buffered until the next chunk
    /// or `finish()`.
    pub fn push_chunk(&mut self, chunk: &str) -> Result<Vec<A2uiMessage>, A2uiError> {
        let mut out = Vec::new();
        let mut rest = chunk;

        while let Some(newline_idx) = rest.find('\n') {
            let segment = &rest[..newline_idx];
            if self.buffer.len().saturating_add(segment.len()) > MAX_A2UI_LINE_BYTES {
                return Err(A2uiError::LimitExceeded {
                    limit_name: "MAX_A2UI_LINE_BYTES".into(),
                    detail: format!(
                        "{} bytes > {MAX_A2UI_LINE_BYTES}",
                        self.buffer.len().saturating_add(segment.len())
                    ),
                });
            }
            self.buffer.push_str(segment);
            let msg_opt = {
                let line = self.buffer.trim_end_matches('\r');
                parse_framed_line(&mut self.line_number, &mut self.messages_parsed, line)?
            };
            if let Some(msg) = msg_opt {
                out.push(msg);
            }
            self.buffer.clear();
            rest = &rest[newline_idx + 1..];
        }

        if !rest.is_empty() {
            if self.buffer.len().saturating_add(rest.len()) > MAX_A2UI_LINE_BYTES {
                return Err(A2uiError::LimitExceeded {
                    limit_name: "MAX_A2UI_LINE_BYTES".into(),
                    detail: format!(
                        "{} bytes > {MAX_A2UI_LINE_BYTES}",
                        self.buffer.len().saturating_add(rest.len())
                    ),
                });
            }
            self.buffer.push_str(rest);
        }

        Ok(out)
    }

    /// Flush any remaining trailing partial line without requiring a final newline.
    pub fn finish(&mut self) -> Result<Vec<A2uiMessage>, A2uiError> {
        if self.buffer.is_empty() {
            return Ok(Vec::new());
        }
        let line = std::mem::take(&mut self.buffer);
        let trimmed = line.trim_end_matches('\r');
        match parse_framed_line(&mut self.line_number, &mut self.messages_parsed, trimmed)? {
            Some(msg) => Ok(vec![msg]),
            None => Ok(Vec::new()),
        }
    }
}

fn parse_framed_line(
    line_number: &mut usize,
    messages_parsed: &mut usize,
    line: &str,
) -> Result<Option<A2uiMessage>, A2uiError> {
    *line_number = line_number.saturating_add(1);
    let parsed = parse_a2ui_jsonl_line(line).map_err(|err| match err {
        A2uiError::MalformedStream { reason } => A2uiError::MalformedStream {
            reason: format!("line {}: {reason}", *line_number),
        },
        other => other,
    })?;
    let Some(msg) = parsed else {
        return Ok(None);
    };
    if *messages_parsed >= MAX_A2UI_STREAM_MESSAGES {
        return Err(A2uiError::LimitExceeded {
            limit_name: "MAX_A2UI_STREAM_MESSAGES".into(),
            detail: format!("exceeded {MAX_A2UI_STREAM_MESSAGES} messages"),
        });
    }
    *messages_parsed += 1;
    Ok(Some(msg))
}

/// Evaluate a deterministic, side-effect-free bounded local A2UI formula expression
/// against a JSON `data_model`.
///
/// Supported syntax:
/// - Literals: `null`, `true`, `false`, finite numbers, `'...'` or `"..."` strings
/// - Data pointers: `@/rfc6901/pointer` (resolved against `data_model`)
/// - Functions: `concat`, `format_number`, `add`, `sub`, `mul`, `div`, `clamp`,
///   `eq`, `ne`, `gt`, `gte`, `lt`, `lte`, `if`, `len`, `coalesce`
pub fn evaluate_local_formula(expr: &str, data_model: &Value) -> Result<Value, A2uiError> {
    if expr.len() > MAX_FORMULA_LEN {
        return Err(A2uiError::LimitExceeded {
            limit_name: "MAX_FORMULA_LEN".into(),
            detail: format!("{} bytes > {MAX_FORMULA_LEN}", expr.len()),
        });
    }
    let mut parser = FormulaParser::new(expr, data_model);
    parser.skip_ws();
    let value = parser.parse_expr(0)?;
    parser.skip_ws();
    if !parser.is_eof() {
        return Err(A2uiError::MalformedStream {
            reason: format!("Unexpected trailing formula token at byte {}", parser.pos),
        });
    }
    Ok(value)
}

struct FormulaParser<'a> {
    src: &'a str,
    pos: usize,
    data_model: &'a Value,
}

impl<'a> FormulaParser<'a> {
    fn new(src: &'a str, data_model: &'a Value) -> Self {
        Self {
            src,
            pos: 0,
            data_model,
        }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.src.len()
    }

    fn rest(&self) -> &'a str {
        &self.src[self.pos..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn skip_ws(&mut self) {
        while let Some(ch) = self.peek() {
            if ch.is_whitespace() {
                self.pos += ch.len_utf8();
            } else {
                break;
            }
        }
    }

    fn parse_expr(&mut self, depth: usize) -> Result<Value, A2uiError> {
        if depth >= MAX_FORMULA_DEPTH {
            return Err(A2uiError::LimitExceeded {
                limit_name: "MAX_FORMULA_DEPTH".into(),
                detail: format!("exceeded {MAX_FORMULA_DEPTH} nested formula levels"),
            });
        }
        self.skip_ws();
        let Some(ch) = self.peek() else {
            return Err(A2uiError::MalformedStream {
                reason: "Empty or truncated formula expression".into(),
            });
        };

        match ch {
            '"' | '\'' => self.parse_string(ch).map(Value::String),
            '@' => self.parse_pointer_lookup(),
            '-' | '0'..='9' => self.parse_number(),
            c if c.is_ascii_alphabetic() || c == '_' => self.parse_ident_or_call(depth),
            other => Err(A2uiError::MalformedStream {
                reason: format!("Unexpected character '{other}' in formula expression"),
            }),
        }
    }

    fn parse_string(&mut self, quote: char) -> Result<String, A2uiError> {
        self.pos += quote.len_utf8();
        let mut out = String::new();
        while let Some(ch) = self.peek() {
            self.pos += ch.len_utf8();
            if ch == quote {
                return Ok(out);
            }
            if ch == '\\' {
                let Some(esc) = self.peek() else {
                    return Err(A2uiError::MalformedStream {
                        reason: "Unterminated escape in formula string literal".into(),
                    });
                };
                self.pos += esc.len_utf8();
                match esc {
                    '\\' => out.push('\\'),
                    '"' => out.push('"'),
                    '\'' => out.push('\''),
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    other => {
                        return Err(A2uiError::MalformedStream {
                            reason: format!("Unsupported escape '\\{other}' in formula string"),
                        });
                    }
                }
            } else {
                out.push(ch);
            }
        }
        Err(A2uiError::MalformedStream {
            reason: "Unterminated string literal in formula expression".into(),
        })
    }

    fn parse_pointer_lookup(&mut self) -> Result<Value, A2uiError> {
        self.pos += 1; // consume '@'
        let start = self.pos;
        while let Some(ch) = self.peek() {
            if ch.is_whitespace() || matches!(ch, ',' | ')') {
                break;
            }
            self.pos += ch.len_utf8();
        }
        let pointer = &self.src[start..self.pos];
        let resolved = resolve_json_pointer(self.data_model, pointer)?;
        Ok(resolved.cloned().unwrap_or(Value::Null))
    }

    fn parse_number(&mut self) -> Result<Value, A2uiError> {
        let start = self.pos;
        if self.peek() == Some('-') {
            self.pos += 1;
        }
        let mut has_digits = false;
        let mut is_float = false;
        while let Some(ch) = self.peek() {
            if ch.is_ascii_digit() {
                has_digits = true;
                self.pos += 1;
            } else if ch == '.' && !is_float {
                is_float = true;
                self.pos += 1;
            } else if matches!(ch, 'e' | 'E') {
                is_float = true;
                self.pos += 1;
                if matches!(self.peek(), Some('+' | '-')) {
                    self.pos += 1;
                }
            } else {
                break;
            }
        }
        let raw = &self.src[start..self.pos];
        if !has_digits {
            return Err(A2uiError::MalformedStream {
                reason: format!("Invalid numeric literal '{raw}'"),
            });
        }
        if !is_float && let Ok(i) = raw.parse::<i64>() {
            return Ok(Value::Number(Number::from(i)));
        }
        let f: f64 = raw.parse().map_err(|_| A2uiError::MalformedStream {
            reason: format!("Invalid numeric literal '{raw}'"),
        })?;
        finite_number_value(f)
    }

    fn parse_ident_or_call(&mut self, depth: usize) -> Result<Value, A2uiError> {
        let start = self.pos;
        while let Some(ch) = self.peek() {
            if ch.is_ascii_alphanumeric() || ch == '_' {
                self.pos += 1;
            } else {
                break;
            }
        }
        let ident = &self.src[start..self.pos];
        self.skip_ws();
        if self.peek() != Some('(') {
            return match ident {
                "null" => Ok(Value::Null),
                "true" => Ok(Value::Bool(true)),
                "false" => Ok(Value::Bool(false)),
                other => Err(A2uiError::MalformedStream {
                    reason: format!("Unknown identifier '{other}' in formula expression"),
                }),
            };
        }

        self.pos += 1; // consume '('
        let mut args = Vec::new();
        loop {
            self.skip_ws();
            if self.peek() == Some(')') {
                self.pos += 1;
                break;
            }
            args.push(self.parse_expr(depth + 1)?);
            self.skip_ws();
            match self.peek() {
                Some(',') => {
                    self.pos += 1;
                }
                Some(')') => {
                    self.pos += 1;
                    break;
                }
                Some(other) => {
                    return Err(A2uiError::MalformedStream {
                        reason: format!(
                            "Expected ',' or ')' after formula argument, got '{other}'"
                        ),
                    });
                }
                None => {
                    return Err(A2uiError::MalformedStream {
                        reason: format!("Unterminated call '{ident}(...)' in formula"),
                    });
                }
            }
        }

        eval_builtin_function(ident, &args)
    }
}

fn eval_builtin_function(name: &str, args: &[Value]) -> Result<Value, A2uiError> {
    match name {
        "concat" => {
            let mut out = String::new();
            for val in args {
                match val {
                    Value::String(s) => out.push_str(s),
                    Value::Number(n) => out.push_str(&n.to_string()),
                    Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
                    Value::Null => {}
                    _ => {
                        return Err(A2uiError::MalformedStream {
                            reason: "concat() only accepts scalar values".into(),
                        });
                    }
                }
            }
            Ok(Value::String(out))
        }
        "format_number" => {
            expect_arity(name, args, 2)?;
            let val = as_finite_f64(&args[0], name)?;
            let decimals = args[1].as_u64().ok_or_else(|| A2uiError::MalformedStream {
                reason: "format_number() decimals argument must be a non-negative integer".into(),
            })?;
            if decimals > 8 {
                return Err(A2uiError::LimitExceeded {
                    limit_name: "format_number_decimals".into(),
                    detail: format!("decimals {decimals} > 8"),
                });
            }
            Ok(Value::String(format!(
                "{val:.prec$}",
                prec = decimals as usize
            )))
        }
        "add" => {
            if args.len() < 2 {
                return Err(A2uiError::MalformedStream {
                    reason: "add() requires at least 2 arguments".into(),
                });
            }
            let mut sum = 0.0_f64;
            for arg in args {
                sum += as_finite_f64(arg, name)?;
            }
            finite_number_value(sum)
        }
        "sub" => {
            expect_arity(name, args, 2)?;
            let a = as_finite_f64(&args[0], name)?;
            let b = as_finite_f64(&args[1], name)?;
            finite_number_value(a - b)
        }
        "mul" => {
            if args.len() < 2 {
                return Err(A2uiError::MalformedStream {
                    reason: "mul() requires at least 2 arguments".into(),
                });
            }
            let mut prod = 1.0_f64;
            for arg in args {
                prod *= as_finite_f64(arg, name)?;
            }
            finite_number_value(prod)
        }
        "div" => {
            expect_arity(name, args, 2)?;
            let a = as_finite_f64(&args[0], name)?;
            let b = as_finite_f64(&args[1], name)?;
            if b == 0.0 {
                return Err(A2uiError::MalformedStream {
                    reason: "div() division by zero".into(),
                });
            }
            finite_number_value(a / b)
        }
        "clamp" => {
            expect_arity(name, args, 3)?;
            let val = as_finite_f64(&args[0], name)?;
            let min = as_finite_f64(&args[1], name)?;
            let max = as_finite_f64(&args[2], name)?;
            if min > max {
                return Err(A2uiError::MalformedStream {
                    reason: "clamp() requires min <= max".into(),
                });
            }
            finite_number_value(val.clamp(min, max))
        }
        "eq" => {
            expect_arity(name, args, 2)?;
            Ok(Value::Bool(values_equal(&args[0], &args[1])))
        }
        "ne" => {
            expect_arity(name, args, 2)?;
            Ok(Value::Bool(!values_equal(&args[0], &args[1])))
        }
        "gt" | "gte" | "lt" | "lte" => {
            expect_arity(name, args, 2)?;
            let a = as_finite_f64(&args[0], name)?;
            let b = as_finite_f64(&args[1], name)?;
            let cmp = match name {
                "gt" => a > b,
                "gte" => a >= b,
                "lt" => a < b,
                "lte" => a <= b,
                _ => unreachable!(),
            };
            Ok(Value::Bool(cmp))
        }
        "if" => {
            expect_arity(name, args, 3)?;
            let cond = args[0]
                .as_bool()
                .ok_or_else(|| A2uiError::MalformedStream {
                    reason: "if() condition must evaluate to boolean".into(),
                })?;
            Ok(if cond {
                args[1].clone()
            } else {
                args[2].clone()
            })
        }
        "len" => {
            expect_arity(name, args, 1)?;
            let count = match &args[0] {
                Value::String(s) => s.chars().count(),
                Value::Array(items) => items.len(),
                Value::Object(map) => map.len(),
                Value::Null => 0,
                _ => {
                    return Err(A2uiError::MalformedStream {
                        reason: "len() expects string, array, object, or null".into(),
                    });
                }
            };
            Ok(Value::Number(Number::from(count as u64)))
        }
        "coalesce" => {
            if args.is_empty() {
                return Err(A2uiError::MalformedStream {
                    reason: "coalesce() requires at least 1 argument".into(),
                });
            }
            for arg in args {
                if !arg.is_null() {
                    return Ok(arg.clone());
                }
            }
            Ok(Value::Null)
        }
        other => Err(A2uiError::UnknownFunction {
            function_id: other.to_owned(),
        }),
    }
}

fn expect_arity(name: &str, args: &[Value], expected: usize) -> Result<(), A2uiError> {
    if args.len() != expected {
        return Err(A2uiError::MalformedStream {
            reason: format!("{name}() expects {expected} arguments, got {}", args.len()),
        });
    }
    Ok(())
}

fn as_finite_f64(value: &Value, fn_name: &str) -> Result<f64, A2uiError> {
    let f = value.as_f64().ok_or_else(|| A2uiError::MalformedStream {
        reason: format!("{fn_name}() expects numeric arguments"),
    })?;
    if !f.is_finite() {
        return Err(A2uiError::MalformedStream {
            reason: format!("{fn_name}() encountered non-finite number"),
        });
    }
    Ok(f)
}

fn finite_number_value(val: f64) -> Result<Value, A2uiError> {
    if !val.is_finite() {
        return Err(A2uiError::MalformedStream {
            reason: "Formula arithmetic overflowed to non-finite value".into(),
        });
    }
    if val.fract() == 0.0 && val >= i64::MIN as f64 && val <= i64::MAX as f64 {
        return Ok(Value::Number(Number::from(val as i64)));
    }
    Number::from_f64(val)
        .map(Value::Number)
        .ok_or_else(|| A2uiError::MalformedStream {
            reason: "Formula arithmetic produced unrepresentable JSON float".into(),
        })
}

fn values_equal(a: &Value, b: &Value) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(fa), Some(fb)) => fa == fb,
        _ => a == b,
    }
}
