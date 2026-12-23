use super::{context::Context, field::Field};
use crate::codebase::ts_resolver::normalize_path;
use no_mistakes_rule_kernel::finding::RuleFinding;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use std::collections::BTreeSet;
use std::path::Path;

mod collect;

pub(super) use collect::frameworks;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    File,
    Directory,
    LiteralRoot,
    Glob,
    RepositoryFileGlob,
    Selector,
}

pub(crate) struct Ref {
    pub(crate) field: String,
    pub(crate) origin: Option<crate::config::source_locations::ConfigPath>,
    pub(super) rule_index: Option<usize>,
    pub(crate) kind: Kind,
    pub(crate) value: String,
}

#[cfg(test)]
pub(crate) fn references(config: &NoMistakesConfig) -> Vec<Ref> {
    let mut refs = Vec::new();
    collect::collect(config, &mut refs, false);
    refs
}

/// Every reference with its path in the merged config.
pub(crate) fn located_references(config: &NoMistakesConfig) -> Vec<Ref> {
    let mut refs = Vec::new();
    collect::collect(config, &mut refs, true);
    refs
}

pub(super) fn lint(
    root: &Path,
    config: &NoMistakesConfig,
    tracked: &BTreeSet<String>,
    context: &Context<'_>,
) -> Result<Vec<RuleFinding>> {
    let mut refs = Vec::new();
    collect::collect(config, &mut refs, context.origins());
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
        Kind::Glob => glob_matches(&item.value, tracked),
        Kind::RepositoryFileGlob => no_mistakes_rule_kernel::validate_options::repository_glob(&item.value)
            .map(|glob| {
                let matcher = glob.compile_matcher();
                tracked.iter().any(|rel| matcher.is_match(rel))
            })
            .unwrap_or(false),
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
