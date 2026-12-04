//! Bounded license/notice document observations, not compliance determinations.

const MAX_LICENSE_FILE_BYTES: usize = 32 * 1024;
const SIGNATURES: &[(&str, &[&str])] = &[
    (
        "license:BSD-3-Clause",
        &[
            "redistribution and use in source and binary forms",
            "neither the name",
        ],
    ),
    (
        "license:MIT",
        &[
            "mit license",
            "permission is hereby granted, free of charge",
        ],
    ),
    (
        "license:Apache-2.0",
        &["apache license", "version 2.0, january 2004"],
    ),
    ("license:AGPL-3.0", &["gnu affero general public license"]),
    (
        "license:LGPL-3.0-only",
        &["gnu lesser general public license", "version 3"],
    ),
    (
        "license:LGPL-2.1-only",
        &["gnu lesser general public license", "version 2.1"],
    ),
    (
        "license:GPL-3.0-only",
        &["gnu general public license", "version 3"],
    ),
    (
        "license:GPL-2.0-only",
        &["gnu general public license", "version 2"],
    ),
    ("license:MPL-2.0", &["mozilla public license", "2.0"]),
    (
        "license:ISC",
        &["isc license", "permission to use, copy, modify"],
    ),
    (
        "license:Unlicense",
        &["this is free and unencumbered software released into the public domain"],
    ),
    (
        "license:CC-BY-4.0",
        &["creative commons", "attribution 4.0"],
    ),
    ("license:CC0-1.0", &["creative commons", "cc0"]),
    ("license:EPL-2.0", &["eclipse public license", "2.0"]),
    (
        "license:Zlib",
        &["zlib", "altered source versions must be plainly marked"],
    ),
];

/// Port a bounded subset of the legacy document signatures. Do not choose a
/// license when more than one signature matches the same document.
pub fn collect_license_file_assertion(
    kind: &str,
    text: &str,
) -> Result<&'static str, &'static str> {
    if !matches!(kind, "license_file" | "copying_file" | "notice_file") {
        return Err("unknown license document kind");
    }
    if text.len() > MAX_LICENSE_FILE_BYTES {
        return Err("license document exceeds 32768 bytes");
    }
    if kind == "notice_file" {
        // A notice can quote third-party terms; its presence is meaningful,
        // but it is not independently treated as the subject's license.
        return Ok("notice-file-present");
    }
    let normalized = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase();
    let mut identified = SIGNATURES.iter().filter_map(|(id, needles)| {
        needles
            .iter()
            .all(|needle| normalized.contains(needle))
            .then_some(*id)
    });
    let signature = identified.next();
    if identified.next().is_some() {
        return Ok("license-file-present");
    }
    // The generic BSD opening alone does not distinguish BSD variants.
    Ok(signature.unwrap_or("license-file-present"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_document_only_emits_a_fixed_assertion() {
        assert_eq!(
            collect_license_file_assertion(
                "license_file",
                "MIT License\nCopyright Private Holder\nPERMISSION IS HEREBY GRANTED, FREE OF CHARGE",
            ),
            Ok("license:MIT")
        );
    }

    #[test]
    fn ambiguous_documents_are_not_promoted() {
        assert_eq!(
            collect_license_file_assertion(
                "copying_file",
                "MIT License Permission is hereby granted, free of charge\nApache License Version 2.0, January 2004",
            ),
            Ok("license-file-present")
        );
        assert_eq!(
            collect_license_file_assertion(
                "license_file",
                "Redistribution and use in source and binary forms",
            ),
            Ok("license-file-present")
        );
    }

    #[test]
    fn notice_is_observed_but_not_mistaken_for_subject_license() {
        assert_eq!(
            collect_license_file_assertion(
                "notice_file",
                "Apache License Version 2.0, January 2004"
            ),
            Ok("notice-file-present")
        );
        assert!(collect_license_file_assertion("notice_file", &" ".repeat(32 * 1024 + 1)).is_err());
    }
}
