//! Keep each Bun execution separate from Vitest setup and mock state.
mod coverage;
mod factories;
mod gaps;
pub(super) use gaps::evaluate_group;
mod helpers;
mod loads;
mod mocks;
mod preload;
mod setup;
use super::{owned::setups::ConfiguredSetups, Resolution};
pub(super) use mocks::Cuts;
use no_mistakes_core::codebase::{
    check_facts::CheckFactMap,
    dependencies::graph::{DepGraph, GraphFiles, NodeId},
    rules::PreparedVitestProjectCatalog,
    test_discovery::{
        compile_project_filter, runner_projects_from_visible_with_catalog, TestRunner,
    },
    ts_resolver::ScopedImportResolver,
    ts_source::relative_slash_path,
};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_core::integration_tests::runner_config;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

#[derive(Default)]
pub(super) struct Catalog {
    pub files: Vec<PathBuf>,
    executions: BTreeMap<PathBuf, Vec<Cuts>>,
}

impl Catalog {
    pub(super) fn prepare(
        root: &Path,
        config: &NoMistakesConfig,
        facts: &CheckFactMap,
        graph: &DepGraph,
        resolution: &Resolution<'_>,
        graph_files: &[PathBuf],
    ) -> anyhow::Result<Self> {
        let mut result = Self::default();
        let (Some(session), Some(catalog)) = (resolution.session, resolution.catalog) else {
            return Ok(result);
        };
        let candidates: Vec<_> = graph_files
            .iter()
            .filter_map(|file| {
                let source = facts.ts.get(file)?;
                let test = source.dynamic_imports.as_ref().filter(|t| t.bun.imported);
                // Failed roots still need SharedRoots' parse-error check after exclusions.
                (source.parse_error.is_some() || test.is_some()).then_some((file, test))
            })
            .collect();
        if candidates.is_empty() {
            return Ok(result);
        }
        let sources = session.source_store_for_path(root);
        let projects = runner_config::with_request_sources(sources.clone(), || {
            if config.tests.bun.configs.is_none() && config.tests.bun.projects.is_empty() {
                let configs = facts
                    .bun_configs
                    .configs(&sources)
                    .values()
                    .map(|path| relative_slash_path(root, path))
                    .collect();
                return no_mistakes_core::integration_tests::project_config::load_projects_from_visible_with_catalog(
                        root, TestRunner::Bun,
                        Some(&no_mistakes_core::config::v2::schema::StringOrList::Many(configs)),
                        facts.files(), catalog,
                    );
            }
            runner_projects_from_visible_with_catalog(
                root,
                config,
                TestRunner::Bun,
                facts.files(),
                catalog,
            )
        })?;
        let filters = projects
            .iter()
            .map(compile_project_filter)
            .collect::<anyhow::Result<Vec<_>>>()?;
        let visible = graph_files
            .iter()
            .cloned()
            .collect::<no_mistakes_core::fx::PathSet>();
        let resolver = ScopedImportResolver::new_in_session(catalog, &visible, session);
        let files = GraphFiles::from_files_for_rules(graph_files.to_vec());
        let resolve = |names: &[String], file: &Path| {
            super::super::dynamic_imports::runtime::resolve_loads(
                names,
                file,
                &resolver,
                &files,
                graph.test_runtime_overlay(),
            )
        };
        // Preload timing depends on the project, not the individual test.
        let prepared: Vec<_> = projects
            .iter()
            .map(|_| std::cell::OnceCell::new())
            .collect();
        for (file, test) in candidates {
            let relative = relative_slash_path(root, file);
            let matches = projects
                .iter()
                .zip(&prepared)
                .zip(&filters)
                .filter(|(_, filter)| filter.is_match(&relative))
                .map(|(project, _)| project);
            let depth = |p: &no_mistakes_core::integration_tests::types::ConfigProject| {
                p.scope
                    .as_deref()
                    .map_or(0, |scope| Path::new(scope).components().count())
            };
            let Some(deepest) = matches.clone().map(|(p, _)| depth(p)).max() else {
                continue;
            };
            result.files.push(file.clone());
            let Some(test) = test else { continue };
            for (project, cache) in matches.filter(|(p, _)| depth(p) == deepest) {
                let preloads = cache.get_or_init(|| Cuts::prepare(project, graph, facts, &resolve));
                let cuts = preloads.for_test(file, test, graph, &resolve);
                result
                    .executions
                    .entry(file.clone())
                    .or_default()
                    .push(cuts);
            }
        }
        Ok(result)
    }
}

mod groups;

pub(super) fn gap(
    root: &Path,
    file: &Path,
    rule: &no_mistakes_core::config::v2::schema::RuleDef,
) -> no_mistakes_rule_kernel::finding::RuleFinding {
    no_mistakes_rule_kernel::finding::RuleFinding {
        rule: super::RULE_ID.into(),
        file: relative_slash_path(root, file),
        line: 1,
        message: rule.with_message("Cannot determine which repository scans run because a Bun preload, mock factory or registration order is unresolved. Use a literal preload path and an unconditional mock.module with a literal replacement before calling the import.".to_owned()),
        target: Some("unanalyzable".into()),
        import: None,
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }
}
