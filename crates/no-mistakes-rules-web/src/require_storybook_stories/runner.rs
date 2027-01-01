pub(super) use super::diagnostics::check_with_resolver;
use super::suppression::unsuppressed_component_keys;
use super::types::{Resolvers, RuleCheck};
use super::{
    all_react_component_keys, colocated_test_covered_components, directly_covered_components,
    dynamic_or_mock_boundary_files, effective_story_patterns, namespace_import_findings,
    reachable_story_files, selected_components, stale_or_blank_allow_findings,
    transitive_covered_components, GlobMatcher, Options, RULE_ID,
};
use anyhow::{bail, Result};
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::rules::path_filter::RulePathFilter;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::config::v2::schema::{NoMistakesConfig, RuleDef};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::sort_findings;
use std::collections::HashSet;
use std::path::Path;

pub(crate) fn validate_target(rule: &RuleDef) -> Result<()> {
    if rule.projects.len() != 1 || rule.applies_to_repository() {
        bail!("{RULE_ID} requires exactly one project target; list one name in `projects` and remove `scope`");
    }
    Ok(())
}

pub(super) fn check_diagnostics_with_resolver(
    root: &Path,
    config: &NoMistakesConfig,
    shared: &CheckFactMap,
    resolvers: Resolvers<'_>,
    inferred_roots: Option<&no_mistakes_core::codebase::config::InferredRoots>,
    defer_suppression: bool,
    source_context: (
        &no_mistakes_core::codebase::ts_source::SourceStore,
        Option<&no_mistakes_core::codebase::analysis_session::AnalysisSession>,
    ),
) -> Result<AnalysisDiagnostics> {
    let (sources, session) = source_context;
    let root = normalize_path(root);
    let mut diagnostics = AnalysisDiagnostics::default();
    let wrapper_index = std::cell::OnceCell::new();
    for rule in config.rule_applications(RULE_ID) {
        validate_target(rule)?;
        let Some(project) = config.projects.get(&rule.projects[0]) else {
            continue;
        };
        let project_root = project
            .root
            .as_deref()
            .map(|path| no_mistakes_core::config::resolve(&root, Path::new(path)))
            .unwrap_or_else(|| root.to_path_buf());
        let project_root = normalize_path(&project_root);
        diagnostics.append(check_rule(RuleCheck {
            session,
            root: &root,
            project_root: &project_root,
            config,
            rule,
            shared,
            resolvers,
            wrapper_index: &wrapper_index,
            inferred_roots,
            defer_suppression,
            sources,
        })?);
    }
    sort_findings(&mut diagnostics.findings);
    sort_findings(&mut diagnostics.advisories);
    Ok(diagnostics)
}
mod allow;
mod execution;
mod uncovered;
use execution::check_rule;

use no_mistakes_core::codebase::testing_analysis::test_filter::TestFileFilter;
use std::sync::Arc;

fn inferred_roots(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    prepared: Option<&no_mistakes_core::codebase::config::InferredRoots>,
) -> no_mistakes_core::codebase::config::InferredRoots {
    match prepared {
        Some(roots) => roots.clone(),
        None if sources.inventory_is_complete() => sources.inferred_roots_for_projects(
            root,
            rule.projects
                .iter()
                .filter_map(|name| config.projects.get(name)),
        ),
        None => Default::default(),
    }
}

fn story_filter(
    root: &Path,
    config: &NoMistakesConfig,
    shared: &CheckFactMap,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
    session: Option<&no_mistakes_core::codebase::analysis_session::AnalysisSession>,
) -> Arc<TestFileFilter> {
    let paths = shared.graph_file_universe();
    if let Some(session) = session {
        return session.test_file_filter_with_visible(root, config, Some(paths));
    }
    Arc::new(TestFileFilter::from_visible_with_sources(
        root,
        config,
        paths,
        Some(sources),
    ))
}

fn boundary_files(
    req: &RuleCheck<'_>,
    low: bool,
    components: &[super::types::Component],
    covered: &std::collections::BTreeSet<String>,
    (opts, allow_files): (&Options, &GlobMatcher),
    catalog_sources: &super::source_failures::SourceFailures<'_>,
) -> HashSet<std::path::PathBuf> {
    if low {
        return Default::default();
    }
    let needs_boundary = !catalog_sources.failed()
        && components.iter().any(|comp| {
            !comp.explicit
                && !covered.contains(&comp.key)
                && !opts.allow_components.contains_key(&comp.key)
                && !allow_files.is_match(&comp.project_file)
        });
    dynamic_or_mock_boundary_files(
        req.project_root,
        req.shared,
        req.resolvers.story,
        needs_boundary.then_some(catalog_sources),
    )
}
