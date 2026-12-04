//! Bounded traversal of explicit relative ECMAScript imports at one Git commit.

use crate::context_code_facts::Language;

pub(crate) fn dialect(path: &str) -> Option<Language> {
    if path.ends_with(".d.ts") || path.ends_with(".d.mts") || path.ends_with(".d.cts") {
        return None;
    }
    Language::for_path(path).filter(|kind| {
        matches!(
            kind,
            Language::JavaScript | Language::TypeScript | Language::Tsx
        )
    })
}

pub(crate) fn explicit_relative(specifier: &str) -> bool {
    (specifier.starts_with("./") || specifier.starts_with("../"))
        && specifier.len() <= 240
        && specifier
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'-' | b'_' | b'.'))
        && dialect(specifier).is_some()
}

pub(crate) fn target_path(importer: &str, specifier: &str) -> Option<String> {
    if !explicit_relative(specifier) {
        return None;
    }
    let parent = importer.rsplit_once('/').map(|(dir, _)| dir);
    let mut parts = parent
        .into_iter()
        .flat_map(|dir| dir.split('/'))
        .collect::<Vec<_>>();
    for part in specifier.split('/') {
        match part {
            "." => {}
            ".." => {
                parts.pop()?;
            }
            "" | "node_modules" | ".git" => return None,
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_specifiers_are_relative_explicit_and_stay_in_git_tree() {
        assert_eq!(
            target_path("src/app.ts", "../shared/ui.tsx").as_deref(),
            Some("shared/ui.tsx")
        );
        assert_eq!(
            target_path("src/app.ts", "./sub/run.mjs").as_deref(),
            Some("src/sub/run.mjs")
        );
        for spec in [
            "react",
            "./util",
            "./index.d.ts",
            "./util.js?raw",
            "file:/util.js",
            "../../outside.js",
            "./x//y.ts",
            "./node_modules/p/index.js",
            r"./hid\u0064en.js",
        ] {
            assert_eq!(target_path("src/app.ts", spec), None, "{spec}");
        }
    }
}
