//! The folder `<rootDir>` in a Jest config's matchers resolves against.

use super::discovery::{extract_property_strings, extract_test_property_strings, Runner};
use crate::codebase::rules::RuleFinding;
use crate::integration_tests::test_config::jest::root_dir::{
    read_jest_config, JestConfigReading, RootDirReading,
};
use std::path::Path;

/// Whether `<rootDir>` patterns of one config have to be dropped: its
/// `rootDir` cannot be read and is never guessed, so the patterns cannot be
/// pointed at the right folder.
pub(super) fn drop_root_dir_patterns(reading: &JestConfigReading) -> bool {
    matches!(reading.root_dir, RootDirReading::Unreadable { .. })
}

/// Whether one config cannot be used at all: its `rootDir` cannot be read
/// while a matcher or setup file uses `<rootDir>`. The config then contributes
/// no matchers and no setup files and does not fall back to the default test
/// names, because a test checked against a partial setup list, or selected by
/// a name Jest would not use, is a false finding.
pub(super) fn config_unusable(reading: &JestConfigReading, source: &str) -> bool {
    (matches!(reading.root_dir, RootDirReading::Unreadable { .. })
        || reading
            .inline_projects
            .iter()
            .any(|project| matches!(project.root_dir, RootDirReading::Unreadable { .. })))
        && uses_root_dir(source)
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
        let Some(source) =
            no_mistakes_rule_kernel::source_access::read_language_source(sources, &file.path)
        else {
            continue;
        };
        let reading = read_jest_config(&file.path, &source);
        let mut lines: Vec<u32> = Vec::new();
        if let RootDirReading::Unreadable { line } = reading.root_dir {
            lines.push(line);
        }
        lines.extend(
            reading
                .inline_projects
                .iter()
                .filter_map(|project| match project.root_dir {
                    RootDirReading::Unreadable { line } => Some(line),
                    _ => None,
                }),
        );
        if lines.is_empty() || !uses_root_dir(&source) {
            continue;
        }
        let rel = crate::codebase::ts_source::relative_slash_path(root, &file.path);
        for line in lines {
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
