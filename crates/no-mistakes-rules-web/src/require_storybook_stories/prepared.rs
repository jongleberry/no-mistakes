use super::{runner::check_diagnostics_with_resolver, types::Resolvers};
use anyhow::Result;
use no_mistakes_core::codebase::rules::require_storybook_stories::PreparedStorybookCheck;
use no_mistakes_core::codebase::ts_resolver::{
    normalize_path, ScopedImportResolver, WorkspaceFallbackResolver,
};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;

pub fn check_with_prepared_facts_for_aggregate(
    input: PreparedStorybookCheck<'_>,
) -> Result<AnalysisDiagnostics> {
    let PreparedStorybookCheck {
        root,
        config,
        prepared_tsconfig_catalog,
        shared,
        inferred_roots,
        session,
        defer_suppression,
        sources,
    } = input;
    let visible_files = shared
        .files()
        .iter()
        .map(|path| normalize_path(path))
        .collect::<no_mistakes_core::fx::PathSet>();
    let scoped =
        ScopedImportResolver::new_in_session(prepared_tsconfig_catalog, &visible_files, session);
    let workspace = session.workspace(root);
    let fallback = WorkspaceFallbackResolver::new(&scoped, &workspace, &visible_files);
    check_diagnostics_with_resolver(
        root,
        config,
        shared,
        Resolvers {
            story: &scoped,
            component: &fallback,
        },
        inferred_roots,
        defer_suppression,
        (sources, Some(session)),
    )
}

#[cfg(test)]
mod tests;
