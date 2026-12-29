use no_mistakes_core::codebase::rules::target_roots;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
pub(crate) use no_mistakes_rules_quality::markdown_scope::{
    markdown_files, mermaid_document_files,
};
use std::path::{Path, PathBuf};

pub(crate) fn scope_roots(root: &Path, config: &NoMistakesConfig, rule: &RuleDef) -> Vec<PathBuf> {
    let mut roots = target_roots(root, config, rule)
        .into_iter()
        .map(|path| normalize_path(&path))
        .collect::<Vec<_>>();
    // A nested project owns its files even when the rule also targets an
    // enclosing repository. Keep the order deterministic for callers that
    // choose the first matching root.
    roots.sort_by(|left, right| {
        right
            .components()
            .count()
            .cmp(&left.components().count())
            .then_with(|| left.cmp(right))
    });
    roots.dedup();
    roots
}
