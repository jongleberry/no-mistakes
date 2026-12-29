use super::{
    is_test_file, Options, RustWork, DEFAULT_SRC_MAX, DEFAULT_TEST_MAX, RUST_MAX_LINES_PER_FILE,
    RUST_NO_INLINE_ALLOWS, RUST_NO_INLINE_TESTS,
};
use anyhow::Result;
use no_mistakes_core::codebase::rules::{
    file_allowed_by_roots_and_skip, path_filter, rule_enabled, skip_dir_set, target_roots,
};
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(crate) fn add_max_lines_work<'a>(
    root: &Path,
    config: &'a NoMistakesConfig,
    all_files: &[PathBuf],
    work: &mut BTreeMap<PathBuf, RustWork<'a>>,
) -> Result<()> {
    if !rule_enabled(config, RUST_MAX_LINES_PER_FILE) {
        return Ok(());
    }
    for rule in config.rule_applications(RUST_MAX_LINES_PER_FILE) {
        let opts: Options = rule.try_rule_options()?;
        let files =
            matching_rust_files(root, config, rule, all_files, &opts.excludes, &opts.roots)?;
        for path in files {
            let limit = if is_test_file(root, &path) {
                opts.test_max.unwrap_or(DEFAULT_TEST_MAX)
            } else {
                opts.src_max.unwrap_or(DEFAULT_SRC_MAX)
            };
            let entry = work.entry(path).or_default();
            entry.applications.push((rule, Some(limit)));
            if !entry.max_limits.contains(&limit) {
                entry.max_limits.push(limit);
            }
        }
    }
    Ok(())
}

pub(crate) fn add_inline_tests_work<'a>(
    root: &Path,
    config: &'a NoMistakesConfig,
    all_files: &[PathBuf],
    work: &mut BTreeMap<PathBuf, RustWork<'a>>,
) -> Result<()> {
    add_inline_directive_work(
        root,
        config,
        all_files,
        work,
        RUST_NO_INLINE_TESTS,
        |entry| {
            entry.inline_tests = true;
        },
    )
}

pub(crate) fn add_inline_allows_work<'a>(
    root: &Path,
    config: &'a NoMistakesConfig,
    all_files: &[PathBuf],
    work: &mut BTreeMap<PathBuf, RustWork<'a>>,
) -> Result<()> {
    add_inline_directive_work(
        root,
        config,
        all_files,
        work,
        RUST_NO_INLINE_ALLOWS,
        |entry| {
            entry.inline_allows = true;
        },
    )
}

fn add_inline_directive_work<'a>(
    root: &Path,
    config: &'a NoMistakesConfig,
    all_files: &[PathBuf],
    work: &mut BTreeMap<PathBuf, RustWork<'a>>,
    rule_id: &str,
    mark: impl Fn(&mut RustWork<'a>),
) -> Result<()> {
    if !rule_enabled(config, rule_id) {
        return Ok(());
    }
    for rule in config.rule_applications(rule_id) {
        let opts: Options = rule.try_rule_options()?;
        let files =
            matching_rust_files(root, config, rule, all_files, &opts.excludes, &opts.roots)?;
        for path in files.into_iter().filter(|path| !is_test_file(root, path)) {
            let entry = work.entry(path).or_default();
            entry.applications.push((rule, None));
            mark(entry);
        }
    }
    Ok(())
}

fn matching_rust_files(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    all_files: &[PathBuf],
    excludes: &[String],
    option_roots: &Option<Vec<PathBuf>>,
) -> Result<Vec<PathBuf>> {
    let target_roots = target_roots(root, config, rule);
    let roots = normalize_roots(root, &target_roots, option_roots);
    let skip = skip_dir_set(config);
    let files: Vec<PathBuf> = all_files
        .iter()
        .filter(|path| {
            file_allowed_by_roots_and_skip(root, &skip, path, &roots)
                && path
                    .extension()
                    .and_then(|extension| extension.to_str())
                    .is_some_and(|extension| extension == "rs")
                && !is_excluded(root, path, excludes)
        })
        .cloned()
        .collect();
    path_filter::filter_rule_files(root, config, rule, &files)
}

pub(crate) fn normalize_roots(
    root: &Path,
    target_roots: &[PathBuf],
    option_roots: &Option<Vec<PathBuf>>,
) -> Vec<PathBuf> {
    option_roots
        .as_deref()
        .map(|roots| {
            roots
                .iter()
                .map(|path| no_mistakes_core::config::resolve(root, path))
                .collect()
        })
        .unwrap_or_else(|| target_roots.to_vec())
        .into_iter()
        .map(|root| normalize_path(&root))
        .collect()
}

pub(crate) fn is_excluded(root: &Path, path: &Path, excludes: &[String]) -> bool {
    let rel = relative_slash_path(root, path);
    excludes.iter().any(|exclude| {
        let pattern = no_mistakes_invocation::RepoPath::slash_os_display(Path::new(exclude));
        rel.contains(pattern.as_str())
    })
}
