use super::{planned_tests, run, saved};
use serde_json::Value;
use std::path::Path;

fn fixture() -> std::path::PathBuf {
    saved("glide-broadcast-impact")
}

fn plan(root: &Path, runner: &str, changed: &str) -> Value {
    run(
        root,
        &[
            "tests",
            "plan",
            runner,
            "--full-suite-threshold=off",
            "--changed-file",
            changed,
        ],
    )
}

fn edge_strings(report: &Value) -> Vec<String> {
    let mut edges: Vec<String> = report
        .as_array()
        .unwrap()
        .iter()
        .map(|edge| {
            format!(
                "{} -> {}",
                edge["from"].as_str().unwrap(),
                edge["to"].as_str().unwrap()
            )
        })
        .collect();
    edges.sort();
    edges
}

#[test]
fn broadcast_edges_follow_subject_filters_and_streams() {
    let report = run(&fixture(), &["queues", "edges"]);
    let mut expected = [
        "src/audit-publisher.ts -> src/events-broadcast.ts#audit.created.deep",
        "src/events-broadcast.ts#audit.created.deep -> src/filtered-subscriber.ts",
        "src/events-broadcast.ts#audit.created.deep -> src/unfiltered-subscriber.ts",
        "src/events-broadcast.ts#inventory.updated -> src/unfiltered-subscriber.ts",
        "src/events-broadcast.ts#inventory.updated -> src/star-barrel-subscriber.ts",
        "src/events-broadcast.ts#orders.created -> src/barrel-subscriber.ts",
        "src/events-broadcast.ts#orders.created -> src/filtered-subscriber.ts",
        "src/events-broadcast.ts#orders.created -> src/class-subscriber.ts",
        "src/events-broadcast.ts#orders.created -> src/factory-filtered-subscriber.ts",
        "src/events-broadcast.ts#orders.created -> src/factory-fixed-subscriber.ts",
        "src/events-broadcast.ts#orders.created -> src/unfiltered-subscriber.ts",
        "src/events-broadcast.ts#orders.placed.customer -> src/unfiltered-subscriber.ts",
        "src/inventory-publisher.ts -> src/events-broadcast.ts#inventory.updated",
        "src/nested-order-publisher.ts -> src/events-broadcast.ts#orders.placed.customer",
        "src/order-publisher.ts -> src/events-broadcast.ts#orders.created",
        "src/other-broadcast.ts#orders.placed -> src/other-stream-subscriber.ts",
        "src/other-order-publisher.ts -> src/other-broadcast.ts#orders.placed",
    ]
    .into_iter()
    .map(str::to_string)
    .collect::<Vec<_>>();
    expected.sort();
    assert_eq!(edge_strings(&report), expected, "{report}");
}

#[test]
fn broadcast_edges_do_not_link_unreadable_filters_as_certain() {
    let report = run(&fixture(), &["queues", "edges"]);
    let text = report.to_string();
    assert!(!text.contains("unreadable-subscriber.ts"), "{text}");
    assert!(!text.contains("class-unreadable-subscriber.ts"), "{text}");
    assert!(!text.contains("factory-unreadable-subscriber.ts"), "{text}");
    assert!(
        !text.contains("factory-internal-unreadable-subscriber.ts"),
        "{text}"
    );
    assert!(!text.contains("renamed-barrel-subscriber.ts"), "{text}");
    assert!(!text.contains("ambiguous-barrel-subscriber.ts"), "{text}");
    assert!(!text.contains("spread-subscriber.ts"), "{text}");
    assert!(
        !text.contains("spread-before-options-subscriber.ts"),
        "{text}"
    );
    assert!(!text.contains("dynamic-publisher.ts"), "{text}");

    let related = run(&fixture(), &["queues", "related", "src/order-publisher.ts"]).to_string();
    assert!(related.contains("filtered-subscriber.ts"), "{related}");
    assert!(related.contains("unfiltered-subscriber.ts"), "{related}");
    assert!(!related.contains("unreadable-subscriber.ts"), "{related}");
    assert!(!related.contains("other-stream-subscriber.ts"), "{related}");
}

#[test]
fn unreadable_broadcast_details_are_reported_as_uncertain() {
    let report = run(&fixture(), &["queues", "check", "--include-diagnostics"]);
    assert!(
        report["findings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|finding| {
                finding["kind"] == "unmatched-producer"
                    && finding["file"] == "src/other-unmatched-publisher.ts"
                    && finding["job"] == "inventory.updated"
            }),
        "{report}"
    );
    let diagnostics = report["diagnostics"].as_array().unwrap();
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic["file"] == "src/unreadable-subscriber.ts"
                && diagnostic["message"] == "dynamic or unresolved queue worker"
        }),
        "{report}"
    );
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic["file"] == "src/dynamic-publisher.ts"
                && diagnostic["message"] == "dynamic or unresolved queue producer"
        }),
        "{report}"
    );
    for file in [
        "src/class-unreadable-subscriber.ts",
        "src/factory-unreadable-subscriber.ts",
        "src/factory-internal-unreadable-subscriber.ts",
        "src/ambiguous-barrel-subscriber.ts",
        "src/spread-subscriber.ts",
        "src/spread-before-options-subscriber.ts",
    ] {
        assert!(
            diagnostics.iter().any(|diagnostic| {
                diagnostic["file"] == file
                    && diagnostic["message"] == "dynamic or unresolved queue worker"
            }),
            "{file} {report}"
        );
    }
    for file in [
        "src/filtered-subscriber.ts",
        "src/barrel-subscriber.ts",
        "src/renamed-barrel-subscriber.ts",
        "src/star-barrel-subscriber.ts",
    ] {
        assert!(
            !diagnostics.iter().any(|diagnostic| {
                diagnostic["file"] == file
                    && diagnostic["message"] == "dynamic or unresolved queue worker"
            }),
            "{file} {report}"
        );
    }
}

#[test]
fn changed_broadcast_subscribers_select_publishing_tests() {
    let events_tests = [
        "src/audit.test.ts",
        "src/dynamic.test.ts",
        "src/inventory.test.ts",
        "src/nested-order.test.ts",
        "src/order.test.ts",
    ];
    for runner in ["vitest", "jest", "bun"] {
        for (changed, expected) in [
            (
                "src/filtered-subscriber.ts",
                &[
                    "src/audit.test.ts",
                    "src/dynamic.test.ts",
                    "src/order.test.ts",
                ][..],
            ),
            (
                "src/class-subscriber.ts",
                &["src/dynamic.test.ts", "src/order.test.ts"][..],
            ),
            (
                "src/factory-filtered-subscriber.ts",
                &["src/dynamic.test.ts", "src/order.test.ts"][..],
            ),
            (
                "src/factory-fixed-subscriber.ts",
                &["src/dynamic.test.ts", "src/order.test.ts"][..],
            ),
            (
                "src/barrel-subscriber.ts",
                &["src/dynamic.test.ts", "src/order.test.ts"][..],
            ),
            ("src/renamed-barrel-subscriber.ts", &[][..]),
            (
                "src/star-barrel-subscriber.ts",
                &["src/dynamic.test.ts", "src/inventory.test.ts"][..],
            ),
            ("src/ambiguous-barrel-subscriber.ts", &events_tests[..]),
            ("src/spread-subscriber.ts", &events_tests[..]),
            ("src/spread-before-options-subscriber.ts", &events_tests[..]),
            ("src/unfiltered-subscriber.ts", &events_tests[..]),
            ("src/class-unreadable-subscriber.ts", &events_tests[..]),
            ("src/factory-unreadable-subscriber.ts", &events_tests[..]),
            (
                "src/factory-internal-unreadable-subscriber.ts",
                &events_tests[..],
            ),
            ("src/unreadable-subscriber.ts", &events_tests[..]),
            (
                "src/other-stream-subscriber.ts",
                &["src/other-order.test.ts"][..],
            ),
        ] {
            let report = plan(&fixture(), runner, changed);
            assert_eq!(report["fallback_triggered"], false, "{runner} {report}");
            assert_eq!(planned_tests(&report), expected, "{runner} {changed}");
        }
    }
}

#[test]
fn queue_and_broadcast_workers_share_the_stream() {
    let root = saved("glide-broadcast-shared-stream");
    let report = run(&root, &["queues", "edges"]);
    let mut expected = [
        "src/shared-broadcast-publisher.ts -> src/shared-streams.ts#shared.event",
        "src/shared-queue-publisher.ts -> src/shared-streams.ts#shared.job",
        "src/shared-streams.ts#shared.event -> src/shared-queue-worker.ts",
        "src/shared-streams.ts#shared.job -> src/shared-broadcast-worker.ts",
        "src/shared-streams.ts#shared.job -> src/shared-queue-worker.ts",
    ]
    .into_iter()
    .map(str::to_string)
    .collect::<Vec<_>>();
    expected.sort();
    assert_eq!(edge_strings(&report), expected, "{report}");
}

#[test]
fn unreadable_factories_keep_ordinary_queue_edges() {
    let root = saved("glide-broadcast-unreadable-factories");
    let report = run(&root, &["queues", "edges"]);
    let mut expected = [
        "src/missing-local-publish.ts -> src/missing-local-broadcast.ts#broadcast.only",
        "src/missing-local-queue.ts -> src/missing-local-broadcast.ts#j",
        "src/missing-local-broadcast.ts#j -> src/missing-local-worker.ts",
        "src/plain-package-publish.ts -> src/plain-package-broadcast.ts#broadcast.only",
        "src/plain-package-queue.ts -> src/plain-package-broadcast.ts#j",
        "src/plain-package-broadcast.ts#j -> src/plain-package-worker.ts",
        "src/star-publish.ts -> src/star-broadcast.ts#broadcast.only",
        "src/star-queue.ts -> src/star-broadcast.ts#j",
        "src/star-broadcast.ts#j -> src/star-worker.ts",
    ]
    .into_iter()
    .map(str::to_string)
    .collect::<Vec<_>>();
    expected.sort();
    assert_eq!(edge_strings(&report), expected, "{report}");
}

#[test]
fn unreadable_factories_are_uncertain_broadcast_subscribers() {
    let root = saved("glide-broadcast-unreadable-factories");
    let report = run(&root, &["queues", "check", "--include-diagnostics"]);
    let diagnostics = report["diagnostics"].as_array().unwrap();
    for file in [
        "src/missing-local-worker.ts",
        "src/plain-package-worker.ts",
        "src/star-worker.ts",
    ] {
        assert!(
            diagnostics.iter().any(|diagnostic| {
                diagnostic["file"] == file
                    && diagnostic["message"] == "dynamic or unresolved queue worker"
            }),
            "{file} {report}"
        );
    }
}

#[test]
fn changed_unreadable_factory_workers_select_queue_and_publish_tests() {
    let root = saved("glide-broadcast-unreadable-factories");
    for runner in ["vitest", "jest", "bun"] {
        for (changed, expected) in [
            (
                "src/plain-package-worker.ts",
                [
                    "src/plain-package-publish.test.ts",
                    "src/plain-package-queue.test.ts",
                ],
            ),
            (
                "src/missing-local-worker.ts",
                [
                    "src/missing-local-publish.test.ts",
                    "src/missing-local-queue.test.ts",
                ],
            ),
            (
                "src/star-worker.ts",
                ["src/star-publish.test.ts", "src/star-queue.test.ts"],
            ),
        ] {
            let report = plan(&root, runner, changed);
            let mut tests = planned_tests(&report);
            tests.sort_unstable();
            assert_eq!(report["fallback_triggered"], false, "{runner} {report}");
            assert_eq!(tests, expected, "{runner} {changed}");
        }
    }
}

fn review_report(case: &str) -> (Vec<String>, Value) {
    let root = saved(&format!("glide-review-{case}"));
    (
        edge_strings(&run(&root, &["queues", "edges"])),
        run(&root, &["queues", "check", "--include-diagnostics"]),
    )
}

#[test]
fn unrelated_publish_preserves_dead_workers() {
    for case in ["literal", "variable"] {
        let (edges, report) = review_report(case);
        assert!(edges.is_empty(), "{case}: {edges:?}");
        assert_eq!(report["diagnostics"], serde_json::json!([]), "{report}");
        let findings = report["findings"].as_array().unwrap();
        assert_eq!(findings.len(), 1, "{report}");
        assert_eq!(findings[0]["kind"], "unmatched-worker");
        assert_eq!(findings[0]["job"], "dead");
    }
}

#[test]
fn wrapped_processor_keeps_fixed_filter() {
    let (edges, _) = review_report("wrapped");
    let subscribers: Vec<_> = edges
        .iter()
        .filter(|edge| edge.ends_with(" -> src/subscriber.ts"))
        .collect();
    assert_eq!(subscribers.len(), 1, "{edges:?}");
    assert!(subscribers[0].contains("#orders.new "), "{edges:?}");
}

#[test]
fn delegated_and_displaced_options_are_uncertain() {
    for case in ["delegated", "positions"] {
        let (edges, report) = review_report(case);
        assert!(
            !edges
                .iter()
                .any(|edge| edge.ends_with(" -> src/subscriber.ts")),
            "{case}: {edges:?}"
        );
        assert!(
            report["diagnostics"]
                .as_array()
                .unwrap()
                .iter()
                .any(|note| note["file"] == "src/subscriber.ts"
                    && note["message"] == "dynamic or unresolved queue worker"),
            "{case}: {report}"
        );
    }
}

#[test]
fn rejected_handler_is_dead_even_with_a_publisher() {
    let (edges, report) = review_report("handler");
    assert!(
        !edges.iter().any(|edge| edge.contains("#billing.paid ->")),
        "{edges:?}"
    );
    assert!(
        report["findings"]
            .as_array()
            .unwrap()
            .iter()
            .any(
                |finding| finding["kind"] == "unmatched-worker" && finding["job"] == "billing.paid"
            ),
        "{report}"
    );
}

#[test]
fn excluded_dynamic_filter_warns_at_publishers() {
    let (_, report) = review_report("scope");
    let notes = report["diagnostics"].as_array().unwrap();
    assert_eq!(notes.len(), 2, "{report}");
    for line in [4, 5] {
        assert!(
            notes.iter().any(|note| note["file"] == "src/publisher.ts"
                && note["line"] == line
                && note["message"]
                    .as_str()
                    .unwrap()
                    .contains("unmatched-producer")),
            "{report}"
        );
    }
}

#[test]
fn shared_job_preserves_ordinary_worker_edge() {
    let (edges, _) = review_report("shared");
    assert!(
        edges
            .iter()
            .any(|edge| edge.contains("#billing.paid -> src/subscriber.ts")),
        "{edges:?}"
    );
    assert!(
        !edges
            .iter()
            .any(|edge| edge.contains("#orders.new -> src/subscriber.ts")),
        "{edges:?}"
    );
}

#[test]
fn only_unreadable_local_publish_remains_uncertain() {
    let (edges, report) = review_report("imports");
    assert!(edges.is_empty(), "{edges:?}");
    assert_eq!(report["findings"], serde_json::json!([]), "{report}");
    let notes = report["diagnostics"].as_array().unwrap();
    assert_eq!(notes.len(), 1, "{report}");
    assert_eq!(notes[0]["line"], 8);
    assert_eq!(notes[0]["message"], "dynamic or unresolved queue producer");
}

#[test]
fn typed_broadcast_receivers_are_unresolved_without_stream_identity() {
    let (edges, report) = review_report("typed");
    assert!(edges.is_empty(), "{edges:?}");
    assert_eq!(report["findings"], serde_json::json!([]), "{report}");
    let notes = report["diagnostics"].as_array().unwrap();
    assert_eq!(notes.len(), 6, "{report}");
    for (file, lines) in [
        ("src/aliases.ts", [6, 9, 13]),
        ("src/receivers.ts", [8, 12, 16]),
    ] {
        for line in lines {
            assert!(
                notes.iter().any(|note| note["file"] == file
                    && note["line"] == line
                    && note["message"] == "dynamic or unresolved queue producer"),
                "{report}"
            );
        }
    }
}

#[path = "publish.rs"]
mod publish;
