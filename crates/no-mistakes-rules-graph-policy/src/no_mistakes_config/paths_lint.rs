use super::context::Context;
use anyhow::Result;
use no_mistakes_core::codebase::rules::no_mistakes_config::paths::{
    required_references, Kind, Ref,
};
use no_mistakes_core::codebase::rules::path_filter::GlobMatcher;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;
use std::path::Path;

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
    let target = normalize_path(&no_mistakes_core::config::resolve(root, Path::new(value)));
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
    GlobMatcher::new(&[pattern.to_string()], "no-mistakes-config path")
        .map(|matcher| tracked.iter().any(|rel| matcher.is_match(rel)))
        .unwrap_or(false)
}
