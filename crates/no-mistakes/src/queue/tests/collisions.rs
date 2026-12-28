use crate::queue::types::RelationshipNode;
use crate::queue::{analyze_project, analyze_project_indexed, related, EdgeKind, RelatedDirection};
use std::path::PathBuf;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/queue/colliding-job-names")
}

#[test]
fn indexed_traversal_expands_colliding_jobs_reached_transitively() {
    // Distinct queue names intentionally collapse to the same public `queues.ts#send` node.
    // Starting outside that node verifies aliases also expand after traversal begins.
    let plain = analyze_project(&fixture(), None, &[]).unwrap();
    let indexed = analyze_project_indexed(&fixture(), None, &[]).unwrap();
    assert_eq!(indexed.report().edges, plain.edges);

    let producer_roots = vec!["producer-alpha.ts".to_string()];
    for depth in [Some(1), Some(2), None] {
        assert_eq!(
            indexed.edge_view(&producer_roots, depth),
            crate::cli::edge_view(&plain.edges, &producer_roots, depth),
        );
    }
    let depth_two = indexed.edge_view(&producer_roots, Some(2));
    assert!(depth_two.iter().any(|edge| edge.to == "worker-alpha.ts"));
    assert!(depth_two.iter().any(|edge| edge.to == "worker-beta.ts"));

    let worker_roots = vec!["worker-alpha.ts".to_string()];
    let dependents = indexed.related(&worker_roots, RelatedDirection::Dependents);
    assert_eq!(
        dependents,
        related(&plain, &worker_roots, RelatedDirection::Dependents),
    );
    assert!(dependents.iter().any(|edge| edge.to == "producer-alpha.ts"));
    assert!(dependents.iter().any(|edge| edge.to == "producer-beta.ts"));

    let queue_order = indexed
        .relationships
        .edges()
        .into_iter()
        .filter_map(|edge| match (&edge.from, &edge.to, edge.kind) {
            (RelationshipNode::File(file), RelationshipNode::Job(job), EdgeKind::QueueEnqueue)
                if file.ends_with("producer-shared.ts") =>
            {
                Some(job.queue_name.clone())
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(queue_order, ["alpha", "beta"]);
}

#[test]
fn cycle_location_and_whole_queue_report_are_stable_across_thread_counts() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/queue/cycle-anchors");
    let mut baseline = None;
    for threads in [1, 2, 4, 2, 1, 4] {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        let report = pool.install(|| analyze_project(&root, None, &[]).unwrap());
        let cycles = report
            .check
            .iter()
            .filter(|finding| finding.kind == "queue-cycle")
            .map(|finding| (finding.file.as_str(), finding.line))
            .collect::<Vec<_>>();
        // The worker on line 4 sends to a sink, outside the alpha -> beta cycle.
        assert_eq!(cycles, [("a.ts", 5)]);
        assert!(!report.edges.is_empty());
        assert!(!report.diagnostics.is_empty());
        assert!(report
            .check
            .iter()
            .any(|finding| finding.kind == "unmatched-producer"));
        let actual = serde_json::to_value(report).unwrap();
        assert_eq!(
            &actual,
            baseline.get_or_insert_with(|| actual.clone()),
            "{threads} threads"
        );
    }
}
