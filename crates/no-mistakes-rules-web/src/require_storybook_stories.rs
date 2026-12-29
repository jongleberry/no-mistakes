use anyhow::Result;
use no_mistakes_core::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_sources_and_session, CheckFactMap,
    CheckFactPlan,
};
use no_mistakes_core::codebase::rules::require_storybook_stories::{
    configure_effort_plan, configured_project_roots, prepare_low_config, RULE_ID,
};
use no_mistakes_core::config::v2::schema::{NoMistakesConfig, RuleDef};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;

mod colocated;
mod config;
mod coverage;
mod coverage_graph;
mod diagnostics;
mod effort;
mod findings;
mod prepared;
pub(crate) mod runner;
mod selection;
mod skipped;
mod source_failures;
mod suppression;
pub(crate) mod types;
mod wrapped;

use colocated::covered_components as colocated_test_covered_components;
use config::effective_story_patterns;
pub use config::{authorize_configured_sources, configured_story_files};
use coverage::{all_react_component_keys, directly_covered_components, reachable_story_files};
use coverage_graph::{dynamic_or_mock_boundary_files, transitive_covered_components};
use findings::{namespace_import_findings, stale_or_blank_allow_findings};
pub use prepared::check_with_prepared_facts_for_aggregate;
use selection::{component_disabled, file_disabled, selected_components};
use types::{GlobMatcher, Options};

pub fn validate_options(rule: &RuleDef, config: &NoMistakesConfig) -> Result<()> {
    types::validate_options(&rule.strict_rule_options()?)?;
    if config.rule_has_effective_target(rule) {
        runner::validate_target(rule)?;
    }
    Ok(())
}

pub fn check(
    root: &Path,
    config: &NoMistakesConfig,
    tsconfig_path: Option<&Path>,
) -> Result<Vec<RuleFinding>> {
    let session = no_mistakes_core::codebase::analysis_session::AnalysisSession::new(
        no_mistakes_core::diagnostics::current(),
    );
    let snapshot = session.visible_paths(root);
    let visible_paths = snapshot.paths_for(root);
    let files = no_mistakes_core::codebase::ts_source::discover_files_from_visible(
        root,
        &config.filesystem.skip_directories,
        &visible_paths,
    );
    let sources = snapshot.source_store_for(root);
    let prepared_config = prepare_low_config(root, config, &files, &sources)?;
    let config = prepared_config.as_ref().unwrap_or(config);
    authorize_configured_sources(
        root,
        config,
        &configured_project_roots(root, config),
        &sources,
    );
    let mut plan = CheckFactPlan {
        react: true,
        symbols: true,
        storybook: true,
        dynamic_imports: prepared_config.is_none(),
        source: true,
        ..Default::default()
    };
    if prepared_config.is_some() {
        configure_effort_plan(config, &mut plan)?;
    }
    let facts = collect_check_facts_with_graph_files_playwright_sources_and_session(
        &session,
        root,
        (files, Vec::new()),
        plan,
        None,
        std::sync::Arc::clone(&sources),
    );
    let catalog = tsconfig_catalog(root, config, tsconfig_path, &visible_paths, &sources)?;
    check_with_facts_and_catalog(root, config, &facts, &catalog, None, &sources, &session)
}

fn check_with_facts_and_catalog(
    root: &Path,
    config: &NoMistakesConfig,
    shared: &CheckFactMap,
    catalog: &no_mistakes_core::codebase::ts_resolver::TsConfigCatalog,
    inferred_roots: Option<&no_mistakes_core::codebase::config::InferredRoots>,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    session: &no_mistakes_core::codebase::analysis_session::AnalysisSession,
) -> Result<Vec<RuleFinding>> {
    let visible_files = shared
        .files()
        .iter()
        .map(|path| no_mistakes_core::codebase::ts_resolver::normalize_path(path))
        .collect::<no_mistakes_core::fx::PathSet>();
    let scoped = no_mistakes_core::codebase::ts_resolver::ScopedImportResolver::new_in_session(
        catalog,
        &visible_files,
        session,
    );
    let workspace = session.workspace(root);
    let fallback = no_mistakes_core::codebase::ts_resolver::WorkspaceFallbackResolver::new(
        &scoped,
        &workspace,
        &visible_files,
    );
    runner::check_with_resolver(
        root,
        config,
        shared,
        types::Resolvers {
            story: &scoped,
            component: &fallback,
        },
        inferred_roots,
        false,
        sources,
    )
}

fn tsconfig_catalog(
    root: &Path,
    config: &NoMistakesConfig,
    tsconfig_path: Option<&Path>,
    visible_paths: &[std::path::PathBuf],
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
) -> Result<no_mistakes_core::codebase::ts_resolver::TsConfigCatalog> {
    if let Some(path) = tsconfig_path {
        let path = no_mistakes_core::config::resolve(root, path);
        let tsconfig = no_mistakes_core::codebase::ts_resolver::resolve_tsconfig_from_visible(
            Some(&path),
            root,
            visible_paths,
        )?;
        return Ok(
            no_mistakes_core::codebase::ts_resolver::TsConfigCatalog::forced(
                root,
                tsconfig,
                Some(no_mistakes_core::codebase::ts_resolver::normalize_path(
                    &path,
                )),
            ),
        );
    }
    let mut candidate_roots = vec![root.to_path_buf()];
    candidate_roots.extend(configured_project_roots(root, config));
    Ok(
        no_mistakes_core::codebase::ts_resolver::TsConfigCatalog::from_visible_and_sources(
            root,
            &candidate_roots,
            visible_paths,
            sources,
        ),
    )
}

#[cfg(test)]
mod effort_policy_tests;
#[cfg(test)]
mod partial_tests;
#[cfg(test)]
mod tests;
