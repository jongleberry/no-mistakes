//! The folder `<rootDir>` in a Jest config's matchers resolves against.

use super::discovery::{extract_property_strings, extract_test_property_strings, Runner};
use crate::codebase::rules::RuleFinding;
use crate::integration_tests::test_config::jest::root_dir::{
    read_root_dir, resolve_effective_root_dir, RootDirReading,
};
use std::path::{Path, PathBuf};

/// The base that `<rootDir>` in one config's matchers resolves against, and
/// whether `<rootDir>` patterns have to be dropped. Jest resolves `<rootDir>`
/// against the config's `rootDir`; a `rootDir` that cannot be read is never
/// guessed, so `<rootDir>` patterns are dropped rather than pointed at the
/// wrong folder.
pub(super) fn matcher_base(config_path: &Path, source: &str, root: &Path) -> (PathBuf, bool) {
    let config_dir = config_path.parent().unwrap_or(root);
    match read_root_dir(config_path, source) {
        RootDirReading::Absent => (config_dir.to_path_buf(), false),
        RootDirReading::Literal(root_dir) => (
            resolve_effective_root_dir(config_dir, Some(&root_dir)),
            false,
        ),
        RootDirReading::Unreadable { .. } => (config_dir.to_path_buf(), true),
    }
}

/// Drops `<rootDir>` patterns when the config's `rootDir` cannot be read.
pub(super) fn keep_readable(patterns: Vec<String>, drop_root_dir: bool) -> Vec<String> {
    if !drop_root_dir {
        return patterns;
    }
    patterns
        .into_iter()
        .filter(|pattern| !pattern.contains("<rootDir>"))
        .collect()
}

/// One finding for each Jest config whose `rootDir` cannot be read while a
/// matcher or setup file uses `<rootDir>`, at the `rootDir` value.
pub(super) fn unreadable_findings(
    root: &Path,
    config_files: &[super::discovery::ConfigFile],
    sources: &crate::codebase::ts_source::SourceStore,
) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    for file in config_files
        .iter()
        .filter(|file| file.runner == Runner::Jest)
    {
        let Some(source) = no_mistakes_rule_kernel::source_access::read_language_source(
            sources, &file.path,
        ) else {
            continue;
        };
        let RootDirReading::Unreadable { line } = read_root_dir(&file.path, &source) else {
            continue;
        };
        if !uses_root_dir(&source) {
            continue;
        }
        let rel = crate::codebase::ts_source::relative_slash_path(root, &file.path);
        let line = line as usize;
        findings.push(RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: super::super::RULE_ID.to_string(),
            file: rel.clone(),
            line,
            message: format!(
                "{rel}:{line}: Jest `rootDir` is unanalyzable, so `<rootDir>` in its matchers is not resolved and the tests it names are not checked; write `rootDir` as a literal string"
            ),
            import: None,
            target: Some("rootDir".to_string()),
        });
    }
    findings
}

fn uses_root_dir(source: &str) -> bool {
    let mut patterns = extract_property_strings(source, "testMatch");
    patterns.extend(extract_test_property_strings(source, "setupFiles"));
    patterns.extend(extract_property_strings(source, "setupFiles"));
    patterns.extend(extract_property_strings(source, "setupFilesAfterEnv"));
    patterns.iter().any(|pattern| pattern.contains("<rootDir>"))
}
