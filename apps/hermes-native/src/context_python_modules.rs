//! Regular-package relative module paths. Package initializers are not run.

pub(crate) fn identifier(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn split(specifier: &str) -> Option<(usize, &str)> {
    let module = specifier.trim_start_matches('.');
    let dots = specifier.len() - module.len();
    (specifier.len() <= 240 && (1..=8).contains(&dots) && module.split('.').all(identifier))
        .then_some((dots, module))
}

pub(crate) fn explicit_relative(specifier: &str) -> bool {
    split(specifier).is_some()
}

pub(crate) fn target_path(
    importer: &str,
    specifier: &str,
    contains: impl Fn(&str) -> bool,
) -> Option<String> {
    let (dots, module) = split(specifier)?;
    let mut dir = importer.rsplit_once('/')?.0;
    // Every level crossed must be an explicit regular package in this commit.
    for step in 0..dots {
        if !contains(&format!("{dir}/__init__.py")) {
            return None;
        }
        if step + 1 < dots {
            dir = dir.rsplit_once('/')?.0;
        }
    }
    let mut target = dir.to_owned();
    let mut parts = module.split('.').peekable();
    while let Some(part) = parts.next() {
        if part == "__init__" {
            return None;
        }
        target.push('/');
        target.push_str(part);
        let initializer = contains(&format!("{target}/__init__.py"));
        let flat = format!("{target}.py");
        if parts.peek().is_none() {
            return (!initializer && contains(&flat)).then_some(flat);
        }
        if !initializer || contains(&flat) {
            return None;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn requires_clear_committed_regular_packages_and_module_files() {
        let paths = [
            "src/pkg/__init__.py",
            "src/pkg/sub/__init__.py",
            "src/pkg/helpers.py",
            "src/pkg/sub/helpers.py",
            "src/pkg/both.py",
            "src/pkg/both/__init__.py",
        ];
        let target = |spec| target_path("src/pkg/sub/main.py", spec, |path| paths.contains(&path));
        assert_eq!(
            target(".helpers").as_deref(),
            Some("src/pkg/sub/helpers.py")
        );
        assert_eq!(target("..helpers").as_deref(), Some("src/pkg/helpers.py"));
        assert_eq!(
            target("..sub.helpers").as_deref(),
            Some("src/pkg/sub/helpers.py")
        );
        for spec in [
            "helpers",
            ".",
            "...outside",
            "..both",
            ".__init__",
            ".via.namespace",
        ] {
            assert_eq!(target(spec), None, "{spec}");
        }
    }
}
