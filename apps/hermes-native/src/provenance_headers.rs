//! Bounded source-header observations. These are declarations, not license conclusions.

/// Maximum byte count accepted by the source-header collector.
pub const MAX_SOURCE_HEADER_BYTES: usize = 4096;

const SPDX_MARKER: &[u8] = b"SPDX-License-Identifier:";

/// Collect explicit SPDX declarations from the initial comment section of the supplied bytes.
///
/// Supports a UTF-8 BOM, shell-style shebangs, whitespace, `#` / `//` line
/// comments (including Rust doc comments), and C-style / HTML block comments.
/// The first non-comment source text ends the header. Matching the marker is
/// ASCII case-insensitive. Declarations are returned in source order, including
/// repeats, without validating SPDX identifiers, operators, or policy.
///
/// The caller supplies the bytes to inspect. This function does not read files
/// or infer anything about bytes outside that input. Oversized inputs,
/// incomplete leading block comments, and unprintable declaration text are
/// reported explicitly. Other source text is not returned.
pub fn collect_spdx_headers(source_prefix: &[u8]) -> Result<Vec<String>, &'static str> {
    if source_prefix.len() > MAX_SOURCE_HEADER_BYTES {
        return Err("source header exceeds 4096 bytes");
    }
    let mut source = source_prefix
        .strip_prefix(b"\xef\xbb\xbf")
        .unwrap_or(source_prefix);
    if source.starts_with(b"#!") && !source.starts_with(b"#![") {
        source = take_line(source).1;
    }

    let mut declarations = Vec::new();
    loop {
        source = source.trim_ascii_start();
        if let Some(body) = source.strip_prefix(b"//") {
            let (line, rest) = take_line(body);
            let line = line
                .strip_prefix(b"/")
                .or_else(|| line.strip_prefix(b"!"))
                .unwrap_or(line);
            collect_declaration(line, &mut declarations)?;
            source = rest;
        } else if let Some(body) = source.strip_prefix(b"#").filter(|b| {
            // Rust attributes are source text, not Python-style comments.
            !b.starts_with(b"[") && !b.starts_with(b"![")
        }) {
            let (line, rest) = take_line(body);
            collect_declaration(line, &mut declarations)?;
            source = rest;
        } else if let Some(body) = source.strip_prefix(b"/*") {
            source = collect_block(body, b"*/", true, &mut declarations)?;
        } else if let Some(body) = source.strip_prefix(b"<!--") {
            source = collect_block(body, b"-->", false, &mut declarations)?;
        } else {
            return Ok(declarations);
        }
    }
}

fn take_line(source: &[u8]) -> (&[u8], &[u8]) {
    if let Some(end) = source.iter().position(|&byte| byte == b'\n') {
        (&source[..end], &source[end + 1..])
    } else {
        (source, &[])
    }
}

fn collect_block<'a>(
    body: &'a [u8],
    closing: &[u8],
    c_style: bool,
    declarations: &mut Vec<String>,
) -> Result<&'a [u8], &'static str> {
    let end = body
        .windows(closing.len())
        .position(|window| window == closing)
        .ok_or("incomplete block comment in source header")?;
    for (index, line) in body[..end].split(|&byte| byte == b'\n').enumerate() {
        let line = line.trim_ascii_start();
        let line = if c_style {
            line.strip_prefix(b"*")
                .or_else(|| {
                    if index == 0 {
                        line.strip_prefix(b"!")
                    } else {
                        None
                    }
                })
                .unwrap_or(line)
        } else {
            line
        };
        collect_declaration(line, declarations)?;
    }
    Ok(&body[end + closing.len()..])
}

fn collect_declaration(line: &[u8], declarations: &mut Vec<String>) -> Result<(), &'static str> {
    let line = line.trim_ascii_start();
    let Some(marker) = line.get(..SPDX_MARKER.len()) else {
        return Ok(());
    };
    if !marker.eq_ignore_ascii_case(SPDX_MARKER) {
        return Ok(());
    }

    let value = std::str::from_utf8(line[SPDX_MARKER.len()..].trim_ascii())
        .map_err(|_| "source header declaration is not UTF-8")?;
    if value
        .chars()
        .any(|character| character.is_control() && character != '\t')
    {
        return Err("source header declaration contains control characters");
    }
    if !value.is_empty() {
        declarations.push(value.to_owned());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn collects_crlf_bom_shebang_doc_and_block_declarations_in_order() {
        let source = b"\xef\xbb\xbf#!/usr/bin/env example\r\n\r\n\
            # SPDX-License-Identifier: MIT\r\n\
            //! spdx-license-identifier: Apache-2.0 OR MIT\r\n\
            /**\r\n * SPDX-License-Identifier: (LicenseRef-Custom AND MIT)\r\n */\r\n\
            /* SPDX-License-Identifier: MIT */\r\n\
            <!-- SPDX-License-Identifier: GPL-2.0-only WITH Classpath-exception-2.0 -->";
        assert_eq!(
            collect_spdx_headers(source).unwrap(),
            [
                "MIT",
                "Apache-2.0 OR MIT",
                "(LicenseRef-Custom AND MIT)",
                "MIT",
                "GPL-2.0-only WITH Classpath-exception-2.0",
            ]
        );
    }

    #[test]
    fn does_not_scan_code_strings_or_trailing_comments() {
        for source in [
            &b"const LICENSE: &str = \"SPDX-License-Identifier: MIT\";"[..],
            &b"r#\"\n// SPDX-License-Identifier: MIT\n\"#"[..],
            &b"let x = 1; // SPDX-License-Identifier: MIT\n// SPDX-License-Identifier: LGPL-3.0-only"[..],
            &b"#![allow(dead_code)]\n// SPDX-License-Identifier: MIT"[..],
        ] {
            assert!(collect_spdx_headers(source).unwrap().is_empty());
        }
        assert_eq!(
            collect_spdx_headers(
                b"// SPDX-License-Identifier: MIT\n/* preface SPDX-License-Identifier: BSD-3-Clause */\nconst X: u8 = 0;\n// SPDX-License-Identifier: MPL-2.0",
            )
            .unwrap(),
            ["MIT"]
        );
    }

    #[test]
    fn checks_byte_bound_before_interpreting_input() {
        let mut source = b"// SPDX-License-Identifier: MIT\n".to_vec();
        source.resize(MAX_SOURCE_HEADER_BYTES, b' ');
        assert_eq!(collect_spdx_headers(&source).unwrap(), ["MIT"]);
        source.push(b' ');
        assert_eq!(
            collect_spdx_headers(&source),
            Err("source header exceeds 4096 bytes")
        );
    }

    #[test]
    fn rejects_incomplete_or_unprintable_declarations_without_echoing_input() {
        assert_eq!(
            collect_spdx_headers(b"/* SPDX-License-Identifier: MIT"),
            Err("incomplete block comment in source header")
        );
        assert_eq!(
            collect_spdx_headers(b"# SPDX-License-Identifier: MIT\x00private"),
            Err("source header declaration contains control characters")
        );
        assert_eq!(
            collect_spdx_headers(b"# SPDX-License-Identifier: MIT\xff"),
            Err("source header declaration is not UTF-8")
        );
        assert!(
            collect_spdx_headers(b"// SPDX-License-Identifier: \r\n")
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            collect_spdx_headers(b"// SPDX-License-Identifier: Unknown-License"),
            Ok(vec!["Unknown-License".to_owned()])
        );
    }
}
