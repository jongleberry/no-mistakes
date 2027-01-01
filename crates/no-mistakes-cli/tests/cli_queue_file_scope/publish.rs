use super::{edge_strings, run, saved};
use serde_json::{json, Value};

fn reports(case: &str) -> (Vec<String>, Value) {
    let root = saved(&format!("glide-publish-{case}"));
    (
        edge_strings(&run(&root, &["queues", "edges"])),
        run(&root, &["queues", "check", "--include-diagnostics"]),
    )
}

fn check_named(report: &Value) {
    let findings = report["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{report}");
    assert_eq!(findings[0]["kind"], "unmatched-producer");
    assert_eq!(findings[0]["job"], "deleted");
    let publisher: Vec<_> = report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|note| note["file"] == "src/publisher.ts")
        .collect();
    assert_eq!(publisher.len(), 1, "{report}");
    assert_eq!(publisher[0]["line"], 4);
    assert!(publisher[0]["message"]
        .as_str()
        .unwrap()
        .contains("unreadable subscription filter"));
}

#[test]
fn unreadable_filter_abstains_only_for_handled_names_on_its_stream() {
    let (edges, report) = reports("named");
    check_named(&report);
    assert_eq!(
        edges,
        [
            "src/publisher.ts -> src/publisher.ts#paid",
            "src/publisher.ts#paid -> src/subscriber.ts",
        ]
    );
    let scoped = run(
        &saved("glide-publish-named"),
        &[
            "queues",
            "check",
            "--include-diagnostics",
            "--config",
            "scoped.yml",
        ],
    );
    check_named(&scoped);
    assert_eq!(
        scoped["diagnostics"].as_array().unwrap().len(),
        1,
        "{scoped}"
    );
}

#[test]
fn imported_broadcast_results_warn_but_unrelated_clients_stay_silent() {
    let (edges, report) = reports("result");
    assert!(edges.is_empty(), "{edges:?}");
    let notes = report["diagnostics"].as_array().unwrap();
    assert_eq!(notes.len(), 2, "{report}");
    for line in [3, 5] {
        assert!(
            notes.iter().any(|note| note["line"] == line
                && note["file"] == "src/publisher.ts"
                && note["message"] == "dynamic or unresolved queue producer"),
            "{report}"
        );
    }
    let findings = report["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 3, "{report}");
    for finding in findings {
        let expected = if finding["job"] == "deleted" {
            "unmatched-worker"
        } else {
            "unmatched-worker-unresolved-producers"
        };
        assert_eq!(finding["kind"], expected, "{report}");
    }
}

#[test]
fn spread_before_forwarded_options_prevents_a_certain_link() {
    let (edges, report) = reports("spread");
    assert!(
        !edges
            .iter()
            .any(|edge| edge.ends_with(" -> src/subscriber.ts")),
        "{edges:?}"
    );
    assert!(
        report["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .any(|note| note["file"] == "src/subscriber.ts"
                && note["message"] == "dynamic or unresolved queue worker"),
        "{report}"
    );
}

#[test]
fn inline_constructors_link_the_same_stream() {
    let (edges, report) = reports("inline");
    assert_eq!(report, json!({"findings": [], "diagnostics": []}));
    assert_eq!(
        edges,
        [
            "src/publisher.ts -> src/publisher.ts#created",
            "src/publisher.ts -> src/publisher.ts#paid",
            "src/publisher.ts#created -> src/subscriber.ts",
            "src/publisher.ts#paid -> src/subscriber.ts",
        ]
    );
}

#[test]
fn shadowed_constructors_neither_publish_nor_consume() {
    let (edges, report) = reports("shadow");
    assert!(edges.is_empty(), "{edges:?}");
    assert_eq!(report["diagnostics"], json!([]));
    let findings = report["findings"].as_array().unwrap();
    assert_eq!(findings.len(), 1, "{report}");
    assert_eq!(findings[0]["kind"], "unmatched-producer");
    assert_eq!(findings[0]["job"], "real");
}

#[test]
fn missing_subscriber_is_an_unmatched_producer() {
    let (edges, report) = reports("missing");
    assert!(edges.is_empty());
    assert_eq!(report["findings"][0]["kind"], "unmatched-producer");
    assert_eq!(report["findings"][0]["job"], "created");
}
