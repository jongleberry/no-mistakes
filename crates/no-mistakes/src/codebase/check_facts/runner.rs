pub(super) mod bun;
use super::{CheckFactPlan, CheckFileFacts, PlaywrightFactPlan};
use crate::codebase::ts_source::FileIdMap;
use std::path::{Path, PathBuf};

#[doc(hidden)]
pub type RunnerConfigFacts = std::collections::BTreeMap<
    PathBuf,
    crate::codebase::testing_analysis::integration::RunnerConfigFileFacts,
>;

pub(crate) fn collect_prepared_runner_facts(
    session: crate::codebase::check_facts::FactRequest<'_>,
    root: &Path,
    file_scope: (&[PathBuf], &[PathBuf]),
    plans: (&CheckFactPlan, &CheckFactPlan),
    playwright: Option<&PlaywrightFactPlan>,
    sources: std::sync::Arc<crate::codebase::ts_source::SourceStore>,
    precollected: &FileIdMap<CheckFileFacts>,
) -> (
    (FileIdMap<CheckFileFacts>, RunnerConfigFacts),
    FileIdMap<CheckFileFacts>,
) {
    let (plan, graph_plan) = plans;
    let (files, graph_only_files) = file_scope;
    let (mut runner_files, _) = split_runner_config_files(files, plan);
    let (runner_graph_files, _) = split_runner_config_files(graph_only_files, plan);
    if let Some(runner) = &plan.integration_runner_configs {
        let known = runner_files
            .iter()
            .chain(&runner_graph_files)
            .collect::<std::collections::BTreeSet<_>>();
        let extra = plan
            .test_reliability_paths
            .keys()
            .filter(|path| {
                runner.contains(path) && !known.contains(path) && !precollected.contains_key(path)
            })
            .cloned()
            .collect::<Vec<_>>();
        runner_files.extend(extra);
    }
    let collect = || {
        let mut facts = super::collect::collect_fact_map_sequential_with_sources(
            session,
            root,
            &runner_files,
            plan,
            playwright,
            &sources,
        );
        facts.extend(super::collect::collect_fact_map_sequential_with_sources(
            session,
            root,
            &runner_graph_files,
            graph_plan,
            playwright,
            &sources,
        ));
        let mut configs = runner_config_facts(&facts);
        if let Some(runner_plan) = &plan.integration_runner_configs {
            for path in runner_plan.paths() {
                if configs.contains_key(path) {
                    continue;
                }
                if let Some(config) = (crate::codebase::testing_analysis::hooks()
                    .runner_parse_path_for_facts)(
                    runner_plan, session.session, path
                ) {
                    configs.insert(path.clone(), config);
                }
            }
        }
        (facts, configs)
    };
    let Some(runner_plan) = &plan.integration_runner_configs else {
        return (
            collect(),
            FileIdMap::with_inventory(std::sync::Arc::clone(sources.inventory())),
        );
    };
    let fact_plan = crate::codebase::testing_analysis::integration::RunnerConfigFactPlan {
        integration_discovery: session.discovery.clone(),
        root: root.to_path_buf(),
        primary_files: files
            .iter()
            .filter(|path| !precollected.contains_key(path))
            .map(|path| crate::codebase::ts_resolver::normalize_path(path))
            .collect(),
        graph_files: graph_only_files
            .iter()
            .filter(|path| !precollected.contains_key(path))
            .map(|path| crate::codebase::ts_resolver::normalize_path(path))
            .collect(),
        primary_plan: plan.clone(),
        graph_plan: graph_plan.clone(),
        playwright: playwright.cloned(),
    };
    let mut collected = None;
    let mut helper_facts = (crate::codebase::testing_analysis::hooks().runner_with_request_cache)(
        runner_plan,
        Some(fact_plan),
        Some(std::sync::Arc::clone(&sources)),
        &mut || {
            collected = Some(collect());
        },
    );
    let collected = collected.expect("runner-config cache callback runs once");
    for (path, helper) in &mut helper_facts {
        if !helper.fact_extraction_panicked
            && plan.production_import_paths.contains(path)
            && helper.production_imports.is_none()
        {
            // The runner cache already read this helper for its facts.
            // ast-grep-ignore: no-discarded-source-read
            if let Ok(source) =
                crate::codebase::ts_source::SourceStore::read_prepared_or_open(Some(&sources), path)
            {
                let mut results = [Some(std::mem::take(helper))];
                let projected = crate::codebase::fact_panic::isolate(session.session, path, || {
                    super::file::production_imports::project(
                        session.session,
                        path,
                        &source,
                        &[super::file::CheckFactVariant {
                            collect_tests: session.collect_tests(plan, path),
                            root,
                            plan,
                            playwright,
                        }],
                        &mut results,
                    );
                    results.into_iter().next().flatten().unwrap_or_default()
                });
                *helper = projected.unwrap_or_else(|error| {
                    super::file_parse_error::panic_facts(root, path, plan, error, Some(source))
                });
            }
        }
    }
    (
        collected,
        FileIdMap::from_iter_with_inventory(
            helper_facts,
            std::sync::Arc::clone(sources.inventory()),
        ),
    )
}

fn split_runner_config_files(
    files: &[PathBuf],
    plan: &CheckFactPlan,
) -> (Vec<PathBuf>, Vec<PathBuf>) {
    let Some(runner_configs) = &plan.integration_runner_configs else {
        return (Vec::new(), files.to_vec());
    };
    files
        .iter()
        .cloned()
        .partition(|path| runner_configs.contains(path))
}

pub(crate) fn runner_config_facts(facts: &FileIdMap<CheckFileFacts>) -> RunnerConfigFacts {
    facts
        .iter()
        .filter_map(|(path, facts)| {
            facts
                .integration_runner_config
                .clone()
                .map(|runner| (path.clone(), runner))
        })
        .collect()
}
