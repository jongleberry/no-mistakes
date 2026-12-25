//! The `rootDir` finding: one for each Jest config whose `rootDir` cannot be
//! read while a matcher or setup file uses `<rootDir>`. A finding is only
//! honest when the config can name a test the rule checks, so it fires only
//! when a visible file inside the rule's project scope matches the config's
//! test patterns and is not selected through another, readable config.

use super::discovery::{extract_property_strings, Runner};
use super::root_dir::uses_root_dir;
use crate::codebase::rules::RuleFinding;
use crate::integration_tests::test_config::jest::root_dir::{
    read_jest_config, RootDirReading,
};
use no_mistakes_rule_kernel::paths::glob_in_directory;
use std::path::{Path, PathBuf};

/// One finding for each Jest config whose `rootDir` cannot be read while a
/// matcher or setup file uses `<rootDir>`. The configs are the ones the rule
/// itself reads, so a Jest config found by name next to listed Vitest configs
/// is covered. `selected` holds the tests the rule checks and `scope` the
/// globs of its `projects` entries: the finding is noise for a config that
/// cannot name a test in scope, because those tests are never its to lose.
pub(in super::super) fn unreadable_root_dir_findings(
    root: &Path,
    config: &crate::config::v2::NoMistakesConfig,
    visible_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    selected: &crate::fx::PathSet,
    scope: &[String],
) -> Vec<RuleFinding> {
    // A rule that selects no Jest execution does not judge Jest configs.
    if !super::SelectedRunners::for_config(config).includes(Runner::Jest) {
        return Vec::new();
    }
    // The prepared path always has runner facts, and its Jest discovery does
    // not depend on what other runners list.
    let config_files = super::runner_catalog::config_files(root, config, visible_files, true);
    unreadable_findings(root, &config_files, sources, visible_files, selected, scope)
}

/// One finding for each Jest config whose `rootDir` cannot be read while a
/// matcher or setup file uses `<rootDir>`, at the `rootDir` value. `selected`
/// holds the test files the rule checks and `scope` the globs of its
/// `projects` entries; both narrow the finding to configs whose loss is real.
fn unreadable_findings(
    root: &Path,
    config_files: &[super::discovery::ConfigFile],
    sources: &crate::codebase::ts_source::SourceStore,
    visible_files: &[PathBuf],
    selected: &crate::fx::PathSet,
    scope: &[String],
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
        if !loses_a_test(root, &file.path, &source, visible_files, selected, scope) {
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

/// Whether dropping one config can leave a test of the rule's scope unchecked.
/// Without a `projects` entry the rule is repository-scoped and any config can
/// name a test it checks. With one, the finding is noise unless a visible file
/// inside the scope matches the config's test patterns and no readable config
/// selects it: out-of-scope tests are never this rule's to lose, and a test
/// another config already checks is not lost. `<rootDir>` patterns can match
/// their suffix at any depth, because the unreadable base folder is never
/// guessed; a plain pattern is anchored at the config's folder.
fn loses_a_test(
    root: &Path,
    config_path: &Path,
    source: &str,
    visible_files: &[PathBuf],
    selected: &crate::fx::PathSet,
    scope: &[String],
) -> bool {
    if scope.is_empty() {
        return true;
    }
    let Some(evidence) = evidence_globs(root, config_path, source) else {
        // The patterns cannot be read as globs: report rather than prove nothing.
        return true;
    };
    let Ok(evidence) = super::build_globset(&evidence) else {
        return true;
    };
    let Ok(scope) = super::build_globset(scope) else {
        return true;
    };
    visible_files.iter().any(|file| {
        let rel = crate::codebase::ts_source::relative_slash_path(root, file);
        if !evidence.is_match(&rel) || !scope.is_match(&rel) {
            return false;
        }
        !selected.contains(&crate::codebase::ts_resolver::normalize_path(file))
    })
}

fn evidence_globs(root: &Path, config_path: &Path, source: &str) -> Option<Vec<String>> {
    let mut patterns = extract_property_strings(source, "testMatch");
    if patterns.is_empty() {
        patterns = crate::codebase::dependencies::VITEST_JEST_TEST_GLOBS
            .iter()
            .map(|pattern| (*pattern).to_string())
            .collect();
    }
    let config_dir = config_path.parent().unwrap_or_else(|| Path::new("."));
    let rel_dir = crate::codebase::ts_source::relative_slash_path(root, config_dir);
    let mut globs = Vec::new();
    for pattern in patterns {
        let pattern = pattern.trim_start_matches("./");
        if pattern.starts_with('!') {
            continue;
        }
        if pattern.contains("<rootDir>") {
            let Some(rest) = pattern.strip_prefix("<rootDir>/") else {
                // `<rootDir>` anywhere else cannot be read as evidence.
                return None;
            };
            globs.push(format!("**/{rest}"));
        } else if rel_dir.is_empty() || rel_dir == "." {
            globs.push(pattern.to_string());
        } else {
            globs.push(glob_in_directory(&rel_dir, pattern));
        }
    }
    if globs.is_empty() {
        return None;
    }
    Some(globs)
}
