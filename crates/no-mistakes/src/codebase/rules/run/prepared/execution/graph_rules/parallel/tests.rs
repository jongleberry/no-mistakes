use super::*;
use crate::codebase::check_facts::{collect_check_facts, CheckFactPlan};
use crate::codebase::check_outcome::CheckFailure;
use crate::codebase::dependencies::graph::{DepGraph, GraphBuildPlan};
use crate::codebase::ts_source::facts::TsFactPlan;
use crate::diagnostics::{current_timing_kind, InvocationObserver};
use std::path::Path;
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

fn pool(threads: usize) -> rayon::ThreadPool {
    rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .unwrap()
}

#[test]
fn overlaps_consumers_with_the_request_observer_and_stages_query_outcomes() {
    let session = AnalysisSession::disabled();
    session.enable_partial_checks();
    let observer = InvocationObserver::new(true);
    let pool = pool(2);
    let (sent, entered) = mpsc::channel();
    let entered = Mutex::new(entered);
    let file = Path::new("scan.ts");
    let result = pool.install(|| {
        with_observer(Some(observer.clone()), || {
            join(&session, |id, scoped| {
                assert!(Arc::ptr_eq(&current().unwrap(), &observer));
                assert_eq!(current_timing_kind(), TimingKind::Parallel);
                assert!(scoped.partial_checks_enabled());
                if id == QUERY {
                    scoped.record_check_failure(CheckFailure::new(id, "missing"));
                    scoped.record_check_file_analysis_gap(id, file);
                    sent.send(std::thread::current().id()).unwrap();
                } else {
                    let other = entered
                        .lock()
                        .unwrap()
                        .recv_timeout(Duration::from_secs(10))
                        .unwrap();
                    assert_ne!(other, std::thread::current().id());
                    assert!(scoped.check_failures().is_empty());
                    assert!(scoped.check_file_analysis_gaps().is_empty());
                }
                Ok(AnalysisDiagnostics::default())
            })
        })
    });
    result.unwrap();
    assert_eq!(
        session.check_failures(),
        [CheckFailure::new(QUERY, "missing")]
    );
    assert_eq!(
        session.check_file_analysis_gaps(),
        [(QUERY.to_owned(), file.to_owned())]
    );
    assert!(pool
        .broadcast(|_| current().is_none())
        .into_iter()
        .all(|clean| clean));
}

#[test]
fn live_error_discards_partial_query_results() {
    let session = AnalysisSession::disabled();
    session.enable_partial_checks();
    let result = join(&session, |id, scoped| {
        if id == QUERY {
            scoped.record_check_failure(CheckFailure::new(QUERY, "ignored"));
            scoped.record_check_file_analysis_gap(QUERY, Path::new("scan.ts"));
        }
        anyhow::bail!("{id}")
    });
    assert_eq!(result.err().unwrap().to_string(), LIVE);
    assert!(session.check_failures().is_empty());
    assert!(session.check_file_analysis_gaps().is_empty());
}

#[test]
fn serial_and_parallel_graph_dispatch_preserve_order_and_application_gates() {
    let root = crate::codebase::ts_resolver::normalize_path(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/parallel-graph-consumers"),
    );
    let config =
        crate::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    let files = vec![root.join("scan.ts")];
    let sources = crate::codebase::rules::source_store_for_files(&files);
    let facts = collect_check_facts(
        &root,
        files,
        CheckFactPlan {
            graph: TsFactPlan {
                imports: true,
                module_bindings: true,
                function_calls: true,
                call_arguments: true,
                per_item_calls: true,
                value_flow: true,
                query_chunk_proofs: true,
                ..Default::default()
            },
            ..Default::default()
        },
    );
    let tsconfig = crate::codebase::ts_resolver::TsConfig {
        dir: root.clone(),
        paths_dir: root.clone(),
        ..Default::default()
    };
    let graph = DepGraph::build_with_plan(
        &root,
        &tsconfig,
        GraphBuildPlan {
            calls: true,
            imports: true,
            effect_selectors: true,
            value_import_selectors: true,
            ..Default::default()
        },
    )
    .unwrap();
    let request = GraphRuleRequest {
        root: &root,
        config: &config,
        config_path: None,
        shared: &facts,
        prepared_graph: None,
        dependency_graph: Some(&graph),
        inferred_roots: None,
        sources: Some(&sources),
        tsconfig_catalog: None,
        prepared_vitest_projects: None,
        prepared_playwright_projects: None,
    };
    let session = AnalysisSession::disabled();
    session.enable_partial_checks();
    let run = |expected_pairs| {
        let observer = InvocationObserver::new(true);
        let output = with_observer(Some(observer.clone()), || {
            super::super::collect_stage(
                crate::codebase::rules::GraphStage::All,
                request,
                Some(&session),
            )
            .unwrap()
        });
        let work = observer.snapshot().work;
        assert_eq!(
            work.get("graph.parallel_consumer_pairs")
                .copied()
                .unwrap_or_default(),
            expected_pairs
        );
        output
    };
    let serial = pool(1).install(|| {
        assert!(!eligible(&request, &session, LIVE, Some(QUERY)));
        run(0)
    });
    pool(2).install(|| {
        assert!(eligible(&request, &session, LIVE, Some(QUERY)));
        assert!(!eligible(&request, &session, LIVE, Some("other")));
        let mut repeated = config.clone();
        repeated.rules.push(config.rules[1].clone());
        assert!(!eligible(
            &GraphRuleRequest {
                config: &repeated,
                ..request
            },
            &session,
            LIVE,
            Some(QUERY)
        ));
        let actual = run(1);
        assert_eq!(actual.findings, serial.findings);
        assert_eq!(actual.advisories, serial.advisories);
        assert!(actual.findings.len() >= 2, "{:?}", actual.findings);
        assert_eq!(actual.findings[0].rule, LIVE);
        assert!(actual.findings[1..]
            .iter()
            .all(|finding| finding.rule == QUERY));
        assert!(session.check_failures().is_empty());
        session.set_check_prerequisite(
            &check_application_key(&config.rules[1], 1),
            Prerequisite::Failed(vec![CheckFailure::new(QUERY, "failed application")]),
        );
        assert!(!eligible(&request, &session, LIVE, Some(QUERY)));
        assert_eq!(run(0).findings, serial.findings[..1]);
    });
}
