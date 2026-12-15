use super::{is_nextjs_api_route, RULE_ID};
use crate::config::v2::schema::NoMistakesConfig;
use anyhow::{bail, Result};
use no_mistakes_playwright::nextjs_no_api_routes::{evaluate_routes, load_routes};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub(crate) fn check_with_facts_for_aggregate(
    root: &Path,
    config: &NoMistakesConfig,
    shared: &crate::codebase::check_facts::CheckFactMap,
    inferred_roots: Option<&crate::codebase::config::InferredRoots>,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    check_with_optional_inferred(root, config, shared, inferred_roots, defer_suppression)
}

fn check_with_optional_inferred(
    root: &Path,
    config: &NoMistakesConfig,
    shared: &crate::codebase::check_facts::CheckFactMap,
    inferred_roots: Option<&crate::codebase::config::InferredRoots>,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    let target_roots = target_roots(&root, config, inferred_roots);
    let mut items = Vec::new();
    for path in shared.files() {
        if !is_nextjs_api_route(path, &target_roots) {
            continue;
        }
        let Some(facts) = shared.ts.get(path) else {
            continue;
        };
        if facts.parse_error.is_some() {
            continue;
        }
        let Some(source) = facts.source.as_ref() else {
            bail!("{} requires source facts for {}", RULE_ID, path.display());
        };
        items.push(SourceItem {
            path: path.as_path(),
            source: source.as_ref(),
        });
    }
    check_items(
        &root,
        config,
        &items,
        |item| item.path,
        |item| item.source,
        inferred_roots,
        defer_suppression,
    )
}

struct SourceItem<'a> {
    path: &'a Path,
    source: &'a str,
}

pub(super) fn check_files(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let target_roots = target_roots(root, config, None);
    let items = load_routes(files, &target_roots)?;
    check_items(
        root,
        config,
        &items,
        |item| item.path.as_path(),
        |item| item.source.as_ref(),
        None,
        false,
    )
}

fn check_items<T>(
    root: &Path,
    config: &NoMistakesConfig,
    items: &[T],
    path_for: impl Fn(&T) -> &Path + Sync,
    source_for: impl Fn(&T) -> &str + Sync,
    inferred_roots: Option<&crate::codebase::config::InferredRoots>,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>>
where
    T: Sync,
{
    let mut findings = Vec::new();
    let mut inferred_roots = inferred_roots.cloned().unwrap_or_default();
    for rule in config.rule_applications(RULE_ID) {
        let target_roots = crate::codebase::rules::target_roots_with_inferred(
            root,
            config,
            rule,
            &mut inferred_roots,
        );
        let filter = crate::codebase::rules::path_filter::RulePathFilter::new_with_inferred(
            root,
            config,
            rule,
            &mut inferred_roots,
        );
        let filter = filter?;
        findings.extend(evaluate_routes(
            root,
            &target_roots,
            items,
            &path_for,
            &source_for,
            |path| filter.is_match(path),
            defer_suppression,
        ));
    }
    no_mistakes_rule_kernel::finding::sort_findings(&mut findings);
    Ok(findings)
}

pub(crate) fn target_roots(
    root: &Path,
    config: &NoMistakesConfig,
    inferred_roots: Option<&crate::codebase::config::InferredRoots>,
) -> Vec<PathBuf> {
    let mut inferred_roots = inferred_roots.cloned().unwrap_or_default();
    let mut roots: Vec<_> = config
        .rule_applications(RULE_ID)
        .into_iter()
        .flat_map(|rule| {
            crate::codebase::rules::target_roots_with_inferred(
                root,
                config,
                rule,
                &mut inferred_roots,
            )
        })
        .collect();
    roots.sort();
    roots.dedup();
    roots
}
