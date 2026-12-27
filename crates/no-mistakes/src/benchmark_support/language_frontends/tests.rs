use super::*;

// In `expected.json`:
// - `imports`: the renamed self::mail::Welcome and its re-export share one source path.
// - `edges`: the raw count repeats a Go use that both the package link and name match report.
//   For Rails, only admin/users#index reaches Admin::UsersController. The
//   six unqualified routes (one GET and five resources) reach UsersController.
//   Four qualified reads also reach the explicit Admin namespace in services.
// - `from . import models` names the users package as well as its member. Its
//   initializer also appears through the resolved module path before deduplication.

#[test]
fn language_frontend_adapters_drive_production_collectors() {
    let fixture = language_frontend_fixture();
    let facts = collect_language_frontend_facts(&fixture);
    let edges = collect_language_frontend_edges(&fixture);
    let globs = match_language_frontend_queue_globs(&fixture);
    assert_distinct_edges(&fixture);
    let expected = LanguageFrontendSummary::expected();
    assert_eq!(facts, expected.facts_only());
    assert_eq!(edges, expected.edges_only());
    assert_eq!(globs, expected.globs_only());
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
