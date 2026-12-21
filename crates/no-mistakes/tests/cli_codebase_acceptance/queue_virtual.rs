use super::common::{file_paths, run_json};
use std::path::PathBuf;

#[test]
fn wrapper_only_queue_anchor_coexists_with_file_queries() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queue-ast-hop/queue-followups/fixture");
    let anchor = "queue:opaque#welcome";
    for (direction, kind, endpoint) in [
        ("deps", "queue-worker", "worker.ts"),
        ("dependents", "queue-enqueue", "enqueue.ts"),
    ] {
        let edges = run_json(
            &root,
            &["queues", "related", anchor, "--direction", direction],
        );
        assert!(
            edges.as_array().unwrap().iter().any(|edge| {
                edge["from"] == anchor && edge["to"] == endpoint && edge["kind"] == kind
            }),
            "{direction}: {edges}"
        );
    }

    let anchor_dependents = run_json(&root, &["dependents", anchor]);
    assert_eq!(anchor_dependents["roots"], serde_json::json!([anchor]));
    assert!(file_paths(&anchor_dependents).is_empty());
    assert_eq!(anchor_dependents["diagnostics"], serde_json::json!([]));
    assert_eq!(run_json(&root, &["related", anchor]), anchor_dependents);

    let anchor_plan = run_json(
        &root,
        &["tests", "plan", "vitest", "--changed-file", anchor],
    );
    assert_eq!(anchor_plan["changed_files"], serde_json::json!([anchor]));
    assert_eq!(anchor_plan["selected_tests"], serde_json::json!([]));
    assert_eq!(anchor_plan["warnings"], serde_json::json!([]));
    assert_eq!(anchor_plan["fallback_triggered"], false);

    let dependents = run_json(&root, &["dependents", "worker.ts"]);
    assert_eq!(file_paths(&dependents), vec!["worker.test.ts"]);
    assert_eq!(run_json(&root, &["related", "worker.ts"]), dependents);

    let plan = run_json(
        &root,
        &["tests", "plan", "vitest", "--changed-file", "worker.ts"],
    );
    assert_eq!(plan["changed_files"], serde_json::json!(["worker.ts"]));
    assert_eq!(plan["fallback_triggered"], false);
    let selected = plan["selected_tests"].as_array().unwrap();
    assert_eq!(selected.len(), 1, "{plan}");
    assert_eq!(selected[0]["test_file"], "worker.test.ts");
}

#[test]
fn native_kafka_support_projects_csharp_and_swift_edges() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/native-kafka-support/fixture");
    let edges = run_json(&root, &["queues", "edges"]);
    let expected = serde_json::json!([
        {"from": "Producer.cs", "to": "sample#sample:shape.created", "kind": "queue-enqueue"},
        {"from": "Producer.swift", "to": "sample#sample:shape.created", "kind": "queue-enqueue"},
        {"from": "producer.rs", "to": "sample#sample:shape.created", "kind": "queue-enqueue"},
        {"from": "producer.ts", "to": "sample#sample:shape.created", "kind": "queue-enqueue"},
        {"from": "sample#sample:shape.created", "to": "Consumer.cs", "kind": "queue-worker"},
        {"from": "sample#sample:shape.created", "to": "Consumer.swift", "kind": "queue-worker"},
        {"from": "sample#sample:shape.created", "to": "consumer.rs", "kind": "queue-worker"},
        {"from": "sample#sample:shape.created", "to": "consumer.ts", "kind": "queue-worker"}
    ]);
    assert_eq!(edges, expected);
}

#[test]
fn csharp_kafka_scoped_receivers_reject_cross_method_false_edges() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/csharp-kafka-scoped-receivers/fixture");
    let edges = run_json(&root, &["queues", "edges"]);
    let expected = serde_json::json!([
        {"from": "RealProducer.cs", "to": "orders#orders:orders.confirmed", "kind": "queue-enqueue"},
        {"from": "RealProducer.cs", "to": "orders#orders:orders.shipped", "kind": "queue-enqueue"},
        {"from": "ScopedProducers.cs", "to": "orders#orders:orders.created", "kind": "queue-enqueue"},
        {"from": "orders#orders:orders.confirmed", "to": "RealConsumer.cs", "kind": "queue-worker"},
        {"from": "orders#orders:orders.created", "to": "ScopedConsumers.cs", "kind": "queue-worker"},
        {"from": "orders#orders:orders.shipped", "to": "RealConsumer.cs", "kind": "queue-worker"}
    ]);
    assert_eq!(edges, expected);
}
