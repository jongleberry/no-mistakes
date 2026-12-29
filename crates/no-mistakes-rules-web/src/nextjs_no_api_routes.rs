use anyhow::Result;
use no_mistakes_core::config::v2::schema::NoMistakesConfig;
use no_mistakes_playwright::nextjs_no_api_routes::prepared::{collect_routes, RouteFacts};
use no_mistakes_playwright::nextjs_no_api_routes::{evaluate_routes, load_routes};
pub use no_mistakes_playwright::nextjs_no_api_routes::{
    finding_for_file, is_nextjs_api_route, RULE_ID,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub fn check_with_facts_for_aggregate(
    root: &Path,
    config: &NoMistakesConfig,
    shared: &no_mistakes_core::codebase::check_facts::CheckFactMap,
    inferred_roots: Option<&no_mistakes_core::codebase::config::InferredRoots>,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(root);
    let target_roots = target_roots(&root, config, inferred_roots);
    let items = collect_routes(shared.files(), &target_roots, |path| {
        let facts = shared.ts.get(path)?;
        Some(RouteFacts {
            source: facts.source.as_deref(),
            parse_error: facts.parse_error.is_some(),
        })
    })?;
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

pub fn check_files(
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
    inferred_roots: Option<&no_mistakes_core::codebase::config::InferredRoots>,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>>
where
    T: Sync,
{
    let mut findings = Vec::new();
    let mut inferred_roots = inferred_roots.cloned().unwrap_or_default();
    for rule in config.rule_applications(RULE_ID) {
        let target_roots = no_mistakes_core::codebase::rules::target_roots_with_inferred(
            root,
            config,
            rule,
            &mut inferred_roots,
        );
        let filter =
            no_mistakes_core::codebase::rules::path_filter::RulePathFilter::new_with_inferred(
                root,
                config,
                rule,
                &mut inferred_roots,
            )?;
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

fn target_roots(
    root: &Path,
    config: &NoMistakesConfig,
    inferred_roots: Option<&no_mistakes_core::codebase::config::InferredRoots>,
) -> Vec<PathBuf> {
    let mut inferred_roots = inferred_roots.cloned().unwrap_or_default();
    let mut roots: Vec<_> = config
        .rule_applications(RULE_ID)
        .into_iter()
        .flat_map(|rule| {
            no_mistakes_core::codebase::rules::target_roots_with_inferred(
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

#[cfg(test)]
mod tests;
