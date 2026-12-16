use crate::codebase::ts_source::{discover_files, relative_slash_path};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use globset::Glob;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::subdirectories::{first_level_subdirs, has_matching_test};
use serde::Deserialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "require-test-per-subdir";

const DEFAULT_TEST_GLOB: &str = "*.test.*";

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) roots: Vec<PathBuf>,
    pub(crate) exclude_dirs: Vec<String>,
    pub(crate) test_glob: Option<String>,
    pub(crate) direct_child: bool,
}

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let skip = &config.filesystem.skip_directories;
    super::selected_files::run_parallel_rule_applications(config, RULE_ID, &|rule| {
        let opts: Options = rule.try_rule_options()?;
        if opts.roots.is_empty() {
            return Ok(vec![]);
        }
        let target_roots = super::target_roots(root, config, rule);
        let files: Vec<PathBuf> = target_roots
            .iter()
            .flat_map(|r| discover_files(r, skip))
            .collect();
        let files = super::path_filter::filter_rule_files(root, config, rule, &files)?;
        scan(
            root,
            &opts,
            &files,
            &super::configured_root::config_file_for_rule(root, config, rule),
        )
    })
}

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    super::configured_root::run_with_origin(
        root,
        config,
        all_files,
        RULE_ID,
        |options: &Options| !options.roots.is_empty(),
        scan,
    )
}

fn scan(
    root: &Path,
    opts: &Options,
    files: &[PathBuf],
    config_file: &str,
) -> Result<Vec<RuleFinding>> {
    let test_glob_str = opts.test_glob.as_deref().unwrap_or(DEFAULT_TEST_GLOB);
    let glob = Glob::new(test_glob_str)?.compile_matcher();
    let exclude_set: HashSet<&str> = opts.exclude_dirs.iter().map(String::as_str).collect();
    let mut findings = Vec::new();

    for rule_root in &opts.roots {
        let abs_root = super::configured_root::normalize_configured_root(root, rule_root);
        if super::configured_root::escapes_repository(root, &abs_root) {
            findings.push(super::configured_root::escape_finding(
                RULE_ID,
                rule_root,
                config_file,
            ));
            continue;
        }

        let subdirs = first_level_subdirs(&abs_root, files, &exclude_set);
        for subdir in subdirs {
            let has_test = has_matching_test(&subdir, files, &glob, opts.direct_child);
            if !has_test {
                let rel = relative_slash_path(root, &subdir);
                findings.push(RuleFinding {
                    causes: Vec::new(),
                    uncovered_lines: Vec::new(),
                    rule: RULE_ID.to_string(),
                    file: rel.clone(),
                    line: 1,
                    message: format!("{rel}: no test file matching '{}' found", test_glob_str),
                    import: None,
                    target: None,
                });
            }
        }
    }
    Ok(findings)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
