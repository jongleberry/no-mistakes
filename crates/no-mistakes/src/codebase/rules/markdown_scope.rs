use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use std::path::{Path, PathBuf};

pub(crate) use no_mistakes_rules_quality::markdown_scope::{
    is_mermaid_document, markdown_files, mermaid_document_files,
};

pub(crate) fn scope_roots(root: &Path, config: &NoMistakesConfig, rule: &RuleDef) -> Vec<PathBuf> {
    let mut roots = super::target_roots(root, config, rule)
        .into_iter()
        .map(|path| crate::codebase::ts_resolver::normalize_path(&path))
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
