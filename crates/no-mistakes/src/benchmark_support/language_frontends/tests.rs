use super::*;

const EXPECTED_FILES: usize = 263;
const EXPECTED_PARSED: usize = 71;
// The renamed self::mail::Welcome and its re-export share one source path.
const EXPECTED_IMPORTS: usize = 66;
const EXPECTED_ENQUEUES: usize = 7;
const EXPECTED_WORKERS: usize = 6;
const EXPECTED_ROUTES: usize = 89;
// The raw count repeats a Go use that both the package link and the name match
// report. The graph keeps one.
const EXPECTED_EDGES: usize = 481;
const EXPECTED_QUEUE_EDGES: usize = 266;
const EXPECTED_GLOB_MATCHES: usize = 263;

#[test]
fn language_frontend_adapters_drive_production_collectors() {
    let fixture = language_frontend_fixture();
    let facts = collect_language_frontend_facts(&fixture);
    let edges = collect_language_frontend_edges(&fixture);
    let globs = match_language_frontend_queue_globs(&fixture);
    assert_distinct_edges(&fixture);
    assert_eq!(
        facts,
        LanguageFrontendSummary {
            files: EXPECTED_FILES,
            parsed_files: EXPECTED_PARSED,
            imports: EXPECTED_IMPORTS,
            enqueues: EXPECTED_ENQUEUES,
            workers: EXPECTED_WORKERS,
            route_handlers: EXPECTED_ROUTES,
            ..LanguageFrontendSummary::default()
        }
    );
    assert_eq!(
        edges,
        LanguageFrontendSummary {
            files: EXPECTED_FILES,
            edges: EXPECTED_EDGES,
            queue_edges: EXPECTED_QUEUE_EDGES,
            ..LanguageFrontendSummary::default()
        }
    );
    assert_eq!(
        globs,
        LanguageFrontendSummary {
            files: EXPECTED_FILES,
            glob_matches: EXPECTED_GLOB_MATCHES,
            ..LanguageFrontendSummary::default()
        }
    );
    assert_eq!(
        collect_language_frontend_facts(&fixture),
        facts,
        "composed fixture collection must be deterministic"
    );
}

#[test]
fn queue_glob_match_evaluates_enqueue_and_worker_lists_independently() {
    let fixture = language_frontend_fixture();
    let enqueue_only = crate::codebase::dependencies::graph::count_queue_glob_matches(
        &fixture.root,
        &fixture.files,
        &["kafka-topics/**".into()],
        &[],
    );
    let worker_only = crate::codebase::dependencies::graph::count_queue_glob_matches(
        &fixture.root,
        &fixture.files,
        &[],
        &["python-celery-django/**".into()],
    );
    let both = crate::codebase::dependencies::graph::count_queue_glob_matches(
        &fixture.root,
        &fixture.files,
        &["kafka-topics/**".into()],
        &["python-celery-django/**".into()],
    );
    assert!(
        enqueue_only > 0,
        "enqueue globs must match kafka-topics files"
    );
    assert!(
        worker_only > 0,
        "worker globs must match python-celery-django files"
    );
    assert_eq!(
        both,
        enqueue_only + worker_only,
        "independent list evaluation must union disjoint enqueue and worker matches"
    );
}

fn assert_distinct_edges(fixture: &LanguageFrontendFixture) {
    let raw = collect_language_frontend_edges_for_bench(LanguageFrontendEdgeRequest {
        root: &fixture.root,
        all_files: &fixture.files,
        languages: &fixture.languages,
        queue_enqueues: &fixture.queue_enqueues,
        queue_workers: &fixture.queue_workers,
        queue_cluster: fixture.queue_cluster.clone(),
    });
    let distinct: std::collections::HashSet<_> = raw.into_iter().collect();
    let mut triples: Vec<_> = distinct
        .iter()
        .map(|(from, to, kind)| {
            let from = from.display_name(&fixture.root).replace('\\', "/");
            let to = to.display_name(&fixture.root).replace('\\', "/");
            format!("{from}\t{to}\t{kind:?}")
        })
        .collect();
    triples.sort();
    insta::assert_snapshot!("language_frontend_edges", triples.join("\n"));
}
