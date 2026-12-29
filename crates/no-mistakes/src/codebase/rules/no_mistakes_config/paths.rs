use super::{context::Context, field::Field};
use crate::codebase::ts_resolver::normalize_path;
use crate::config::v2::NoMistakesConfig;
use anyhow::{Context as _, Result};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;
use std::path::Path;

mod collect;

pub(super) use collect::frameworks;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    File,
    Directory,
    LiteralRoot,
    Glob,
    RepositoryFileGlob,
    Selector,
}

pub struct Ref {
    pub field: String,
    pub origin: Option<crate::config::source_locations::ConfigPath>,
    pub(super) rule_index: Option<usize>,
    pub kind: Kind,
    /// The path as the author wrote it, for messages.
    pub value: String,
    /// What to match instead of `value`, when a project root in it needs escaping.
    pub glob: Option<String>,
}

/// Every path the config names. `origins` adds each one's path in the merged config.
pub fn references(config: &NoMistakesConfig, origins: bool) -> Vec<Ref> {
    let mut refs = required_references(config, origins);
    for (field, value) in collect::test_paths::runner_globs(config, origins) {
        collect::push(&mut refs, field, Kind::Glob, &value);
    }
    refs
}

/// Both path checks require literal runner configs. Runner globs are optional
/// and are checked once against the complete inventory by `runner_warnings`.
pub fn required_references(config: &NoMistakesConfig, origins: bool) -> Vec<Ref> {
    let mut refs = Vec::new();
    collect::collect(config, &mut refs, origins);
    refs
}

pub(crate) fn runner_warnings(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[std::path::PathBuf],
) -> Result<Vec<String>> {
    use crate::codebase::ts_source::relative_slash_path;
    use no_mistakes_rule_kernel::paths::without_dot_slash;

    let mut warnings = Vec::new();
    for (field, pattern) in collect::test_paths::runner_globs(config, false) {
        let matcher = globset::Glob::new(without_dot_slash(&pattern))
            .with_context(|| {
                format!(
                    "{}: invalid runner config glob `{pattern}`; fix the glob syntax or remove this entry",
                    field.label
                )
            })?
            .compile_matcher();
        if !files
            .iter()
            .any(|file| matcher.is_match(relative_slash_path(root, file)))
        {
            warnings.push(format!(
                "{}: `{pattern}` matches no visible runner configs. Check the pattern if you expected a match.",
                field.label
            ));
        }
    }
    Ok(warnings)
}

pub(super) fn lint(
    root: &Path,
    config: &NoMistakesConfig,
    tracked: &BTreeSet<String>,
    context: &Context<'_>,
) -> Result<Vec<RuleFinding>> {
    let refs = required_references(config, context.origins());
    let root = normalize_path(root);
    Ok(refs
        .into_iter()
        .filter_map(|item| missing(&root, item, tracked, context))
        .collect())
}

fn missing(
    root: &Path,
    item: Ref,
    tracked: &BTreeSet<String>,
    context: &Context<'_>,
) -> Option<RuleFinding> {
    let present = match item.kind {
        Kind::Glob => glob_matches(item.glob.as_ref().unwrap_or(&item.value), tracked),
        Kind::RepositoryFileGlob => {
            no_mistakes_rule_kernel::validate_options::repository_glob(&item.value)
                .map(|glob| {
                    let matcher = glob.compile_matcher();
                    tracked.iter().any(|rel| matcher.is_match(rel))
                })
                .unwrap_or(false)
        }
        Kind::File => tracked.contains(item.value.trim_start_matches("./")),
        Kind::Directory => directory_present(&item.value, tracked),
        Kind::LiteralRoot => literal_root_present(root, &item.value, tracked),
        Kind::Selector => {
            directory_present(&item.value, tracked) || glob_matches(&item.value, tracked)
        }
    };
    (!present).then(|| {
        context.finding_ref(
            &item,
            format!(": missing {} `{}`", kind_label(item.kind), item.value),
        )
    })
}

fn kind_label(kind: Kind) -> &'static str {
    match kind {
        Kind::File => "file",
        Kind::Directory | Kind::LiteralRoot => "directory",
        Kind::Glob | Kind::RepositoryFileGlob | Kind::Selector => "path",
    }
}

fn literal_root_present(root: &Path, value: &str, tracked: &BTreeSet<String>) -> bool {
    let target = normalize_path(&crate::config::resolve(root, Path::new(value)));
    match target.strip_prefix(root) {
        Ok(relative) => {
            let relative = no_mistakes_invocation::RepoPath::slash_os_display(relative);
            directory_present(relative.as_str(), tracked)
        }
        Err(_) => root.starts_with(&target),
    }
}

fn directory_present(value: &str, tracked: &BTreeSet<String>) -> bool {
    let prefix = value.trim_start_matches("./").trim_end_matches('/');
    if prefix.is_empty() || prefix == "." {
        return true;
    }
    tracked.contains(prefix)
        || tracked
            .iter()
            .any(|rel| rel == prefix || rel.starts_with(&format!("{prefix}/")))
}

fn glob_matches(pattern: &str, tracked: &BTreeSet<String>) -> bool {
    crate::codebase::rules::path_filter::GlobMatcher::new(
        &[pattern.to_string()],
        "no-mistakes-config path",
    )
    .map(|matcher| tracked.iter().any(|rel| matcher.is_match(rel)))
    .unwrap_or(false)
}
