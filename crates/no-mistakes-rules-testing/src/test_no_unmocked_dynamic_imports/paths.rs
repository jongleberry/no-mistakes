use no_mistakes_rule_kernel::paths::{literal_path_glob, rebase_glob, relative_slash_path};
use std::path::{Path, PathBuf};
pub fn normalize_matcher_patterns(root: &Path, base: &Path, patterns: Vec<String>) -> Vec<String> {
    patterns
        .into_iter()
        .map(|pattern| normalize_matcher_pattern(root, base, pattern))
        .collect()
}

fn normalize_matcher_pattern(root: &Path, base: &Path, pattern: String) -> String {
    if pattern == "<rootDir>" {
        return literal_path_glob(&relative_slash_path(root, base));
    }
    if let Some(rest) = pattern.strip_prefix("<rootDir>/") {
        return rebase_glob(root, base, rest);
    }
    if let Some(rest) = pattern.strip_prefix("./") {
        return rebase_glob(root, base, rest);
    }
    pattern
}

pub fn resolve_setup_file(base: &Path, setup: &str) -> PathBuf {
    if setup == "<rootDir>" {
        return base.to_path_buf();
    }
    if let Some(rest) = setup.strip_prefix("<rootDir>/") {
        return base.join(rest);
    }
    no_mistakes_rule_kernel::paths::resolve(base, Path::new(setup))
}

#[cfg(test)]
mod tests;
