use crate::codebase::ts_source::discover_files;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub use no_mistakes_rules_quality::subdirectories::RULE_ID;
use no_mistakes_rules_quality::subdirectories::{check_subdir, first_level_subdirs, PackageSpec};

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) packages: Vec<PackageSpec>,
}

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let files = discover_files(root, &config.filesystem.skip_directories);
    check_with_files(root, config, &files)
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
        |options: &Options| !options.packages.is_empty(),
        scan,
    )
}

fn scan(
    root: &Path,
    opts: &Options,
    files: &[PathBuf],
    config_file: &str,
) -> Result<Vec<RuleFinding>> {
    let file_set: HashSet<&PathBuf> = files.iter().collect();
    let mut findings = Vec::new();

    for spec in &opts.packages {
        let abs_root = super::configured_root::normalize_configured_root(root, &spec.root);
        if super::configured_root::escapes_repository(root, &abs_root) {
            findings.push(super::configured_root::escape_finding(
                RULE_ID,
                &spec.root,
                config_file,
            ));
            continue;
        }
        let subdirs = first_level_subdirs(&abs_root, files, &HashSet::new());
        for subdir in subdirs {
            check_subdir(root, &subdir, spec, files, &file_set, &mut findings)?;
        }
    }
    Ok(findings)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
