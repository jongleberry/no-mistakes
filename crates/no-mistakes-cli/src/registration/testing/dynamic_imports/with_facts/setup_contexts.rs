use super::super::RULE_ID;
use super::{config, setup_mocks};
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, GraphFiles};
use no_mistakes_core::codebase::ts_resolver::ScopedImportResolver;
use no_mistakes_core::codebase::ts_source::has_disable_file_comment;
use no_mistakes_core::config::v2::Unanalyzable;
use no_mistakes_core::fx::FxHashMap;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rules_testing::test_no_unmocked_dynamic_imports::setups::Execution;
use rayon::prelude::*;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

// Setup summaries can be shared, but only Bun replays preload registrations in order.
#[derive(Eq, PartialEq)]
pub(super) struct Run {
    pub(super) execution: Execution,
    pub(super) bun: bool,
}

pub(super) struct PreparedTest {
    pub(super) file: PathBuf,
    pub(super) contexts: Vec<Run>,
    pub(super) setup_needed: bool,
}

pub(super) struct Prepared {
    pub(super) tests: Vec<PreparedTest>,
    pub(super) mocks: FxHashMap<Execution, HashSet<PathBuf>>,
    pub(super) diagnostics: AnalysisDiagnostics,
}

pub(super) struct Request<'a> {
    pub(super) projections: &'a super::projections::Projections,
    pub(super) audit: &'a super::receivers::ReceiverAudit,
    pub(super) root: &'a Path,
    pub(super) bun: &'a [super::bun::Project],
    pub(super) test_files: Vec<PathBuf>,
    pub(super) prepared: &'a config::PreparedConfig,
    pub(super) selected: config::SelectedRunners,
    pub(super) resolver: &'a ScopedImportResolver<'a>,
    pub(super) graph: &'a DepGraph,
    pub(super) graph_files: &'a GraphFiles,
    pub(super) visible_files: &'a no_mistakes_core::fx::PathSet,
    pub(super) shared: &'a CheckFactMap,
    pub(super) defer_suppression: bool,
    pub(super) low: bool,
    pub(super) unanalyzable: Unanalyzable,
}

pub(super) fn prepare(request: Request<'_>) -> Result<Prepared> {
    let mut tests = request
        .test_files
        .into_iter()
        .map(|file| {
            let rel_path =
                no_mistakes_core::codebase::ts_source::relative_slash_path(request.root, &file);
            let (bun, other) = request.prepared.runner_ownership(&rel_path);
            let bun_owned = bun || request.prepared.separate_bun_run(&file, &rel_path);
            let mut contexts = if other || !bun_owned {
                config::executions(&rel_path, request.prepared.setup_data(), request.selected)
            } else {
                Vec::new()
            };
            let imported = super::bun::imports_runner(request.shared, &file);
            if !bun_owned && imported {
                super::bun::preloads(request.bun, &rel_path, &mut contexts);
            }
            let mut contexts = contexts
                .into_iter()
                .map(|execution| Run {
                    execution,
                    bun: imported,
                })
                .collect::<Vec<_>>();
            if bun {
                let mut bun_contexts = vec![Execution::default()];
                super::bun::preloads(request.bun, &rel_path, &mut bun_contexts);
                for execution in bun_contexts {
                    let run = Run {
                        execution,
                        bun: true,
                    };
                    if !contexts.contains(&run) {
                        contexts.push(run);
                    }
                }
            }
            PreparedTest {
                contexts,
                setup_needed: needs_setup_mocks(request.shared, &file, request.defer_suppression),
                file,
            }
        })
        .collect::<Vec<_>>();
    let mut unique = tests
        .iter()
        .filter(|test| test.setup_needed)
        .flat_map(|test| test.contexts.iter().map(|run| run.execution.clone()))
        .collect::<Vec<_>>();
    unique.sort();
    unique.dedup();
    // Each distinct setup closure is independent of the test that matched it.
    // Warm all graph traversals before the parallel per-test loop.
    let mut pairs = unique
        .into_par_iter()
        .map(|execution| {
            let projection = request.projections.select(
                request.graph,
                request.prepared.setup_data(),
                execution.project,
                request.resolver,
            );
            let runtime = projection
                .edges
                .as_deref()
                .unwrap_or_else(|| request.graph.test_runtime_overlay());
            let outcome = setup_mocks::with_facts(setup_mocks::Request {
                audit: request.audit,
                root: request.root,
                setup_files: &execution.files,
                runtime,
                resolver: request.resolver,
                graph: request.graph,
                graph_files: request.graph_files,
                visible_files: request.visible_files,
                shared: request.shared,
                low: request.low,
                unanalyzable: request.unanalyzable,
            })?;
            let known = super::per_test::helper_mocks::registrations_known(
                runtime,
                &request.projections.gaps,
                &outcome.reached,
            );
            Ok((execution, outcome, known))
        })
        .collect::<Result<Vec<_>>>()?;
    pairs.sort_by(|left, right| left.0.cmp(&right.0));
    let mut diagnostics = AnalysisDiagnostics::default();
    let mut uncertain = HashSet::new();
    let mocks = pairs
        .into_iter()
        .map(|(files, outcome, known)| {
            if !known {
                uncertain.insert(files.clone());
            }
            diagnostics.findings.extend(outcome.diagnostics.findings);
            diagnostics
                .advisories
                .extend(outcome.diagnostics.advisories);
            (files, outcome.mocks)
        })
        .collect();
    // An unread setup helper may register mocks for any import in this execution.
    for test in &mut tests {
        if test.setup_needed {
            test.contexts
                .retain(|context| !uncertain.contains(&context.execution));
        }
    }
    Ok(Prepared {
        tests,
        mocks,
        diagnostics,
    })
}

fn needs_setup_mocks(shared: &CheckFactMap, file: &Path, defer_suppression: bool) -> bool {
    let Some(facts) = shared.ts.get(file) else {
        return false;
    };
    let Some(source) = facts.source.as_deref() else {
        return false;
    };
    let disabled = has_disable_file_comment(source, RULE_ID);
    if disabled && (facts.parse_error.is_some() || !defer_suppression) {
        return false;
    }
    facts.parse_error.is_none() && facts.dynamic_imports.is_some()
}
