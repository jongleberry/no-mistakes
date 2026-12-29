use anyhow::Result;
use no_mistakes_core::codebase::rules::configured_root;
use no_mistakes_core::codebase::ts_source::discover_files;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::subdirectories::{
    check_subdir, first_level_subdirs, PackageSpec, RULE_ID,
};
use serde::Deserialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) packages: Vec<PackageSpec>,
}

pub(crate) fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let files = discover_files(root, &config.filesystem.skip_directories);
    check_with_files(root, config, &files)
}

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    configured_root::run_with_origin(
        root,
        config,
        all_files,
        RULE_ID,
        |options: &Options| !options.packages.is_empty(),
        scan,
    )
}

pub(crate) fn scan(
    root: &Path,
    opts: &Options,
    files: &[PathBuf],
    config_file: &str,
) -> Result<Vec<RuleFinding>> {
    let file_set: HashSet<&PathBuf> = files.iter().collect();
    let mut findings = Vec::new();

    for spec in &opts.packages {
        let abs_root = configured_root::normalize_configured_root(root, &spec.root);
        if configured_root::escapes_repository(root, &abs_root) {
            findings.push(configured_root::escape_finding(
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
