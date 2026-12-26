use super::prepare::Inputs;
use super::{
    prepare, Arc, DepGraph, HashSet, ImpactGraph, PreparedGraphBuild, PreparedImpactGraph,
    PreparedImpactGraphRequest, Result, TestFileFilter, TestRunner,
};
use crate::integration_tests::test_config::jest::mapper::compile_mapper;
use crate::tests::{plan, queue_globs, unread_markdown};

include!("missing_facts.rs");

pub(super) fn finish(
    request: PreparedImpactGraphRequest<'_>,
    inputs: Inputs,
) -> Result<PreparedImpactGraph> {
    let PreparedImpactGraphRequest {
        root,
        config,
        config_path,
        visible,
        sources,
        session,
        additional_indexable,
        additional_fact_plan,
        ..
    } = request;
    let Inputs {
        projects,
        graph_plan,
        mut graph_files,
        codebase_config,
        catalog,
        tsconfig,
    } = inputs;
    let visible_paths = visible.paths_for(root);
    let test_filter = TestFileFilter::for_impact_from_prepared_projects(
        root,
        config,
        &visible_paths,
        projects.project_filters(),
    );
    let vitest_projects = prepare::runner_projects(&projects, TestRunner::Vitest);
    let jest_projects = prepare::runner_projects(&projects, TestRunner::Jest);
    // Optional JS config failures leave native impact available.
    let discover = |runner| {
        no_mistakes::codebase::test_discovery::discover_tests_from_prepared_projects(
            root,
            config,
            runner,
            &projects,
            &visible_paths,
            &tsconfig,
        )
    };
    let optional = |runner| {
        projects
            .prepared_projects(runner)
            .map(|_| discover(runner))
            .transpose()
            .map(Option::unwrap_or_default)
    };
    let vitest_discovered = optional(TestRunner::Vitest)?;
    let jest_discovered = optional(TestRunner::Jest)?;
    let cargo_discovered = graph_plan
        .rust_impact
        .then(|| discover(TestRunner::Cargo))
        .transpose()?;
    let prepared_graph_config =
        no_mistakes::codebase::dependencies::graph::prepare_graph_config_with_test_filter(
            root,
            graph_plan,
            &codebase_config,
            config,
            visible,
            test_filter.clone(),
        )?
        .with_all_queue_edges();
    let (mut fact_plan, fact_context) =
        no_mistakes::codebase::dependencies::graph::ts_fact_plan_and_context_for_plan_with_prepared(
            root,
            graph_plan,
            &prepared_graph_config,
        );
    fact_plan.include(additional_fact_plan);
    let mut facts = projects.graph_facts().clone();
    let mut fact_paths = graph_files.indexable().to_vec();
    fact_paths.extend_from_slice(additional_indexable);
    fact_paths.sort();
    fact_paths.dedup();
    let (remaining, serial_fact_paths) = missing_facts(&facts, &fact_paths);
    if no_mistakes::playwright::integration_routes::configured(config) {
        let playwright = prepared_graph_config
            .playwright_fact_plan(root, &tsconfig, visible)?
            .ok_or_else(|| anyhow::anyhow!("routeCoverageSources requires prepared graph facts"))?;
        let checks = no_mistakes::codebase::check_facts::collect_precollected_route_facts(
            session,
            root,
            (Vec::new(), fact_paths, true),
            no_mistakes::codebase::check_facts::CheckFactPlan {
                graph: fact_plan,
                graph_context: fact_context.clone(),
                ..Default::default()
            },
            playwright,
            no_mistakes::codebase::check_facts::PrecollectedRouteFacts {
                ts: facts,
                routes: projects.graph_route_occurrences().clone(),
            },
            Arc::clone(sources),
        );
        facts = no_mistakes::codebase::ts_source::facts::TsFactMap::from_shared_iter_with_plan(
            checks
                .ts
                .iter()
                .map(|(path, facts)| (path.clone(), Arc::clone(&facts.ts))),
            checks.graph_plan(),
        );
        facts.integration_route_links = checks.integration_route_links;
    } else {
        facts.extend(
        crate::codebase::ts_source::facts::collect_ts_facts_with_context_sources_and_session_serializing_paths(
            session,
            &remaining,
            fact_plan,
            &fact_context,
            sources,
            &serial_fact_paths,
        ),
      );
    }
    let mappers: Vec<_> = jest_projects
        .iter()
        .filter(|project| !project.module_name_mapper.is_empty())
        .filter_map(|project| compile_mapper(&project.module_name_mapper).ok())
        .collect();
    if let Some(admitted) = graph_files.admit_skipped_imports_with_jest(
        crate::codebase::dependencies::graph::SkippedImportProbe {
            tsconfig: &tsconfig,
            tsconfig_catalog: Some(&catalog),
            workspace: prepared_graph_config.workspace(),
            import_resolution_cache: None,
            session,
        },
        &facts,
        &mappers,
        |paths| {
            use crate::codebase::ts_source::facts::collect_ts_facts_with_context_sources_and_session as collect;
            collect(session, paths, fact_plan, &fact_context, sources)
        },
    )? {
        facts.extend(admitted);
    }
    let graph = DepGraph::build_with_plan_files_prepared_config_facts_resolution_cache_and_session(
        PreparedGraphBuild {
            root,
            tsconfig: &tsconfig,
            tsconfig_catalog: Some(&catalog),
            plan: graph_plan,
            graph_files: &graph_files,
            config_path,
            prepared: &prepared_graph_config,
            facts: Some(&facts),
            import_resolution_cache: None,
            dotnet_facts: projects.dotnet_facts(),
            swift_facts: projects.swift_facts(),
            swift_reverse_seeds: None,
            visible_paths: Some(visible),
        },
        Arc::clone(session),
    )?;
    Ok(PreparedImpactGraph {
        impact: ImpactGraph {
            config_warnings: projects
                .dotnet_facts()
                .map(|facts| plan::dotnet_warnings::evaluation(root, sources, facts))
                .unwrap_or_default()
                .into_iter()
                .chain(queue_globs::warnings(root, config, sources, &visible_paths))
                .chain(plan::unread_sources::warnings(root, None, sources, &[]))
                .collect(),
            unread_markdown: unread_markdown::unread_pages_with_dependents(
                graph_files.all(),
                sources,
                &graph,
            ),
            graph: graph.with_vitest_setup_projects(projects.vitest_setup_projects()),
            test_filter,
            vitest_projects,
            jest_projects,
            jest_gaps: projects.jest_gaps,
            unresolved_vitest_projects: projects.unresolved_vitest_projects,
            cargo_discovered,
            vitest_discovered,
            jest_discovered,
            visible_files: visible_paths.iter().cloned().collect(),
        },
        facts,
    })
}
