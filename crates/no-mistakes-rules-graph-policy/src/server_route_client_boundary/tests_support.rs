use super::*;

pub(super) fn check_with_facts_for_aggregate(
    root: &Path,
    config: &NoMistakesConfig,
    shared: &no_mistakes_core::codebase::check_facts::CheckFactMap,
    inferred_roots: Option<&no_mistakes_core::codebase::config::InferredRoots>,
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(shared.files());
    diagnostics_with_facts_for_aggregate_and_session(
        root,
        config,
        shared,
        &sources,
        inferred_roots,
        defer_suppression,
        None,
    )
    .map(|output| output.findings)
}
