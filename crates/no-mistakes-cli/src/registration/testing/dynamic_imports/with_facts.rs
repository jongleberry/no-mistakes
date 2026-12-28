use super::RuleFinding;
use super::{config, manual_mocks, matching_test_files_with_filter, reachable};
use anyhow::Result;
use dashmap::DashMap;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, GraphFiles};
use no_mistakes_core::codebase::rules::{runtime_aliases, suppression, vitest_project_catalog};
use no_mistakes_core::codebase::ts_resolver::ScopedImportResolver;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_core::perf_trace::trace;
use rayon::prelude::*;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

mod bun;
mod entrypoints;
mod graph;
pub use entrypoints::{check_with_facts, check_with_prepared_facts};
mod per_test;
mod projections;
mod receivers;
mod request;

#[cfg(test)]
pub(super) use no_mistakes_core::codebase::rules::test_no_unmocked_dynamic_imports::supplement_runner_facts;
pub use request::check as check_standalone;

mod setup_contexts;
pub(crate) mod setup_low;
mod setup_mocks;
mod tsconfig_catalog;

pub(crate) use graph::check_with_prepared_facts_and_session;

use no_mistakes_rules_testing::test_no_unmocked_dynamic_imports::report::{
    assemble, PerTestResult,
};

pub(super) use super::{PreparedDynamicFindings, PreparedFactsGraphRequest};

pub(crate) fn check_with_prepared_facts_graph_and_session(
    request: PreparedFactsGraphRequest<'_>,
) -> Result<Vec<RuleFinding>> {
    Ok(check_with_prepared_facts_graph_and_session_with_suppression(request)?.findings)
}

pub(crate) fn check_with_prepared_facts_graph_and_session_with_suppression(
    request: PreparedFactsGraphRequest<'_>,
) -> Result<PreparedDynamicFindings> {
    let PreparedFactsGraphRequest {
        root,
        config,
        tsconfig_catalog,
        shared,
        graph,
        session,
        sources,
        defer_suppression,
    } = request;
    let files = shared.files().to_vec();
    let visible_files = files
        .iter()
        .cloned()
        .collect::<no_mistakes_core::fx::PathSet>();
    // Dynamic-import policy is filesystem-scoped even when another consumer
    // shares a graph built from the complete repository universe.
    let graph_files = GraphFiles::from_files_for_rules(files.clone());
    let resolver = ScopedImportResolver::new_in_session(tsconfig_catalog, &visible_files, session);
    let manual_mocks = trace("test_no_unmocked_dynamic_imports.manual_mocks", || {
        manual_mocks::discover_from_files(root, &files)
    });
    let prepared = trace("test_no_unmocked_dynamic_imports.prepare_config", || {
        config::prepare_with_runner_facts(
            root,
            config,
            &files,
            sources,
            &shared.integration_runner_configs,
        )
    })?;
    vitest_project_catalog::record_unresolved_vitest_projects(
        session,
        super::RULE_ID,
        prepared.unresolved_vitest(),
    );
    let effort = setup_low::policy(config)?;
    let mut test_files = matching_test_files_with_filter(root, &files, prepared.test_filter());
    test_files.retain(|file| !prepared.setups_unknown(root, file));
    let audit = receivers::ReceiverAudit::default();
    let projections = projections::Projections::default();
    let prepared_contexts = setup_contexts::prepare(setup_contexts::Request {
        projections: &projections,
        audit: &audit,
        root,
        bun: &bun::projects(root, config, &files, tsconfig_catalog, session, shared)?,
        test_files,
        setup_data: prepared.setup_data(),
        selected: config::SelectedRunners::for_config(config),
        resolver: &resolver,
        graph,
        graph_files: &graph_files,
        visible_files: &visible_files,
        shared,
        defer_suppression,
        low: effort.low,
        unanalyzable: effort.unanalyzable,
    })?;
    let empty_mocks = HashSet::new();

    let named_roots = reachable::named_roots(root, config, &files);

    let per_test = no_mistakes_core::perf_trace::trace(
        "test_no_unmocked_dynamic_imports.per_test_analysis",
        || {
            prepared_contexts
                .tests
                .into_par_iter()
                .map(|test| {
                    test.contexts
                        .into_iter()
                        .map(|execution| {
                            let projection = projections.select(
                                graph,
                                prepared.setup_data(),
                                execution.project,
                                &resolver,
                            );
                            let setup_mocks = if test.setup_needed {
                                prepared_contexts
                                    .mocks
                                    .get(&execution)
                                    .expect("setup mocks were precomputed")
                            } else {
                                &empty_mocks
                            };
                            per_test::analyze(
                                per_test::Request {
                                    audit: &audit,
                                    root,
                                    config,
                                    resolver: &resolver,
                                    graph,
                                    graph_files: &graph_files,
                                    visible_files: &visible_files,
                                    manual_mocks: &manual_mocks,
                                    setup_mocks,
                                    setup_files: &execution.files,
                                    shared,
                                    dependency_cache: &projection.cache,
                                    runtime: projection
                                        .edges
                                        .as_deref()
                                        .map(|edges| (edges, &projections.gaps)),
                                    defer_suppression,
                                    named_roots: &named_roots,
                                },
                                test.file.clone(),
                            )
                        })
                        .collect::<Result<Vec<_>>>()
                })
                .collect::<Result<Vec<_>>>()
        },
    )?;

    let mut diagnostics = prepared_contexts.diagnostics;
    for file in projections.gaps {
        diagnostics.unanalyzable(
            effort.unanalyzable,
            runtime_aliases::finding(root, super::RULE_ID, &file),
        );
    }
    for finding in audit.findings(root, graph, shared) {
        diagnostics.unanalyzable(effort.unanalyzable, finding);
    }
    for finding in prepared.unreadable_matchers() {
        diagnostics.unanalyzable(effort.unanalyzable, finding.clone());
    }
    let mut shape_findings = diagnostics.findings;
    let mut advisories = diagnostics.advisories;
    if !defer_suppression {
        suppression::suppress_rule_findings_with_sources(root, &mut shape_findings, sources);
        suppression::suppress_rule_findings_with_sources(root, &mut advisories, sources);
    }
    let (findings, suppression_sources) = assemble(shape_findings, per_test);
    advisories.sort();
    advisories.dedup();
    Ok(PreparedDynamicFindings {
        findings,
        suppression_sources,
        advisories,
    })
}

#[cfg(test)]
mod tests;
