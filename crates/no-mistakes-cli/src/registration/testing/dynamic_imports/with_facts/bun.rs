use super::{CheckFactMap, NoMistakesConfig};
use no_mistakes_core::codebase::{analysis_session::AnalysisSession, ts_resolver::TsConfigCatalog};
use no_mistakes_core::integration_tests::{project_config, runner_config, types::Framework};
use no_mistakes_rules_testing::test_no_unmocked_dynamic_imports::{
    runner_filter::build_globset, setups::Execution,
};
use std::path::{Path, PathBuf};

pub(super) struct Project {
    include: globset::GlobSet,
    exclude: globset::GlobSet,
    files: Vec<PathBuf>,
    depth: usize,
}

pub(super) fn imports_runner(shared: &CheckFactMap, file: &Path) -> bool {
    shared
        .ts
        .get(file)
        .and_then(|f| f.dynamic_imports.as_ref())
        .is_some_and(|f| f.bun.imported)
}

pub(super) fn projects_for_rule(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    catalog: &TsConfigCatalog,
    session: &AnalysisSession,
    shared: &CheckFactMap,
) -> anyhow::Result<Vec<Project>> {
    let selected = config
        .rule_applications(super::super::RULE_ID)
        .iter()
        .any(|rule| !rule.tests.bun.is_empty());
    projects(root, config, files, catalog, session, shared, selected)
}

fn projects(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    catalog: &TsConfigCatalog,
    session: &AnalysisSession,
    shared: &CheckFactMap,
    selected: bool,
) -> anyhow::Result<Vec<Project>> {
    if !selected && !files.iter().any(|f| imports_runner(shared, f)) {
        return Ok(Vec::new());
    }
    let projects =
        runner_config::with_request_sources(session.source_store_for_path(root), || {
            project_config::load_projects_from_visible_with_catalog(
                root,
                Framework::Bun,
                config.tests.bun.configs.as_ref(),
                files,
                catalog,
            )
        })?;
    projects
        .into_iter()
        .map(|project| {
            Ok(Project {
                include: build_globset(&project.include)?,
                exclude: build_globset(&project.exclude)?,
                files: project
                    .vitest_setup
                    .into_iter()
                    .filter_map(|s| s.resolved_path)
                    .collect(),
                depth: project.scope.as_deref().map_or(0, |p| {
                    Path::new(p)
                        .components()
                        .filter(|c| matches!(c, std::path::Component::Normal(_)))
                        .count()
                }),
            })
        })
        .collect()
}

pub(super) fn preloads(projects: &[Project], file: &str, contexts: &mut Vec<Execution>) {
    let matching = projects
        .iter()
        .filter(|p| p.include.is_match(file) && !p.exclude.is_match(file));
    if let Some(depth) = matching.clone().map(|p| p.depth).max() {
        let base = std::mem::take(contexts);
        for project in matching.filter(|p| p.depth == depth) {
            contexts.extend(base.iter().cloned().map(|mut execution| {
                execution.files.extend_from_slice(&project.files);
                execution
            }));
        }
    }
}

pub(super) fn possible_preloads(
    shared: &CheckFactMap,
    setup_files: &[PathBuf],
    mocks: &std::collections::HashSet<PathBuf>,
    resolve: impl Fn(&[String], &Path) -> std::collections::HashSet<PathBuf>,
) -> std::collections::HashSet<PathBuf> {
    let mut possible = mocks.clone();
    for setup in setup_files {
        if let Some(facts) = shared
            .ts
            .get(setup)
            .and_then(|f| f.dynamic_imports.as_ref())
        {
            possible.extend(resolve(&facts.bun.deferred_names(true), setup));
        }
    }
    possible
}
