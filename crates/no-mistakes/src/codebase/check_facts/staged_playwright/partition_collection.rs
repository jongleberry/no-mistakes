use super::super::{CheckFactPlan, CheckFileFacts, PlaywrightFactPlan};
use super::helpers::{collect_test_partition, graph_plan, with_imports};
use super::partitions::FilePartitions;
use crate::codebase::check_facts::file::requires_facts;
use crate::codebase::ts_source::FileIdMap;
use std::collections::BTreeMap;
use std::path::Path;

#[path = "nav_closure.rs"]
mod nav_closure;

pub(super) fn collect_partitions(
    session: crate::codebase::check_facts::FactRequest<'_>,
    root: &Path,
    partitions: &FilePartitions,
    plan: &mut CheckFactPlan,
    playwright: &PlaywrightFactPlan,
    sources: &crate::codebase::ts_source::SourceStore,
    supplemental: super::super::SupplementalFactInput<'_, &mut FileIdMap<CheckFileFacts>>,
) {
    let super::super::SupplementalFactInput {
        facts,
        call_sites: supplemental_call_sites,
    } = supplemental;
    let call_tests = if supplemental_call_sites.is_empty() {
        Vec::new()
    } else {
        let supplemental =
            crate::codebase::check_facts::PathMembership::new(supplemental_call_sites);
        partitions
            .playwright_only_tests
            .iter()
            .filter(|path| supplemental.contains(path))
            .cloned()
            .collect::<Vec<_>>()
    };
    let ordinary_tests = (!call_tests.is_empty()).then(|| {
        let calls = crate::codebase::check_facts::PathMembership::new(&call_tests);
        partitions
            .playwright_only_tests
            .iter()
            .filter(|path| !calls.contains(path))
            .cloned()
            .collect::<Vec<_>>()
    });
    let collect_nav_closure = (plan.graph.playwright_navigation || playwright.navigation_closure)
        && playwright.paths().next().is_some();
    let with_nav = |mut partition_plan: CheckFactPlan| {
        if collect_nav_closure {
            partition_plan.graph.playwright_navigation = true;
            partition_plan.graph.module_initialization = plan.graph.module_initialization;
        }
        partition_plan
    };
    let test_partitions = [
        (
            &partitions.scoped_tests,
            with_nav(with_imports(plan.clone())),
        ),
        (
            &partitions.graph_tests,
            with_nav(with_imports(graph_plan(plan))),
        ),
        (
            ordinary_tests
                .as_ref()
                .unwrap_or(&partitions.playwright_only_tests),
            with_nav(with_imports(CheckFactPlan {
                postgres_importer_evidence: plan.needs_sql_importers(),
                nested_control_paths: plan.nested_control_paths.clone(),
                shared_pending_id_paths: plan.shared_pending_id_paths.clone(),
                retry_idempotency: plan.retry_idempotency,
                vitest_default_exclude_paths: plan.vitest_default_exclude_paths.clone(),
                csp_allowed_origins_paths: plan.csp_allowed_origins_paths.clone(),
                dynamodb_access_safety_scans: plan.dynamodb_access_safety_scans.clone(),
                complexity_paths: plan.complexity_paths.clone(),
                test_reliability_paths: plan.test_reliability_paths.clone(),
                test_body_paths: plan.test_body_paths.clone(),
                playwright_fixture_support: plan.playwright_fixture_support,
                test_reliability_project_lists: plan.test_reliability_project_lists,
                playwright_test_flow: plan.playwright_test_flow,
                ..CheckFactPlan::default()
            })),
        ),
    ];
    for (files, partition_plan) in test_partitions {
        collect_test_partition(
            session,
            root,
            files,
            partition_plan,
            playwright,
            sources,
            facts,
        );
    }
    if !call_tests.is_empty() {
        let mut call_plan = with_imports(CheckFactPlan {
            postgres_importer_evidence: plan.needs_sql_importers(),
            nested_control_paths: plan.nested_control_paths.clone(),
            shared_pending_id_paths: plan.shared_pending_id_paths.clone(),
            retry_idempotency: plan.retry_idempotency,
            vitest_default_exclude_paths: plan.vitest_default_exclude_paths.clone(),
            csp_allowed_origins_paths: plan.csp_allowed_origins_paths.clone(),
            dynamodb_access_safety_scans: plan.dynamodb_access_safety_scans.clone(),
            complexity_paths: plan.complexity_paths.clone(),
            test_reliability_paths: plan.test_reliability_paths.clone(),
            test_body_paths: plan.test_body_paths.clone(),
            playwright_fixture_support: plan.playwright_fixture_support,
            test_reliability_project_lists: plan.test_reliability_project_lists,
            playwright_test_flow: plan.playwright_test_flow,
            ..CheckFactPlan::default()
        });
        call_plan.graph.call_sites = true;
        let call_plan = with_nav(call_plan);
        collect_test_partition(
            session,
            root,
            &call_tests,
            call_plan,
            playwright,
            sources,
            facts,
        );
    }
    let playwright_facts = facts
        .iter()
        .filter_map(|(path, facts)| facts.playwright.as_ref().map(|facts| (path.clone(), facts)))
        .collect::<BTreeMap<_, _>>();
    if playwright.demands_text_imports(&playwright_facts) {
        plan.graph
            .include(crate::codebase::ts_source::facts::TsFactPlan::imports());
    }
    if collect_nav_closure {
        nav_closure::collect_spec_import_closure(
            session, root, partitions, plan, playwright, sources, facts,
        );
    }
    let source_partitions = [
        (&partitions.scoped_sources, plan.clone()),
        (&partitions.graph_sources, graph_plan(plan)),
        (&partitions.playwright_only_sources, graph_plan(plan)),
    ];
    for (files, partition_plan) in source_partitions {
        collect_test_partition(
            session,
            root,
            files,
            partition_plan,
            playwright,
            sources,
            facts,
        );
    }
    if partitions
        .remaining_scoped
        .iter()
        .any(|path| requires_facts(root, plan, path, Some(playwright)))
    {
        collect_test_partition(
            session,
            root,
            &partitions.remaining_scoped,
            plan.clone(),
            playwright,
            sources,
            facts,
        );
    }
    if !plan.graph.is_empty()
        || !plan.call_site_paths.is_empty()
        || !plan.nested_control_paths.is_empty()
        || !plan.shared_pending_id_paths.is_empty()
        || plan.retry_idempotency
        || !plan.vitest_default_exclude_paths.is_empty()
        || !plan.csp_allowed_origins_paths.is_empty()
        || !plan.dynamodb_access_safety_scans.is_empty()
        || !plan.complexity_paths.is_empty()
        || !plan.test_reliability_paths.is_empty()
        || !plan.test_body_paths.is_empty()
    {
        collect_test_partition(
            session,
            root,
            &partitions.remaining_graph,
            graph_plan(plan),
            playwright,
            sources,
            facts,
        );
    }
}
