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

fn assert_publish_warnings(case: &str, lines: &[u64], message: &str) {
    let (edges, report) = reports(case);
    assert!(edges.is_empty(), "{edges:?}");
    assert_eq!(report["findings"], json!([]), "{report}");
    let notes = report["diagnostics"].as_array().unwrap();
    let publisher = notes
        .iter()
        .filter(|note| note["file"] == "src/publisher.ts")
        .map(|note| {
            assert!(
                note["message"].as_str().unwrap().contains(message),
                "{report}"
            );
            note["line"].as_u64().unwrap()
        })
        .collect::<Vec<_>>();
    assert_eq!(publisher, lines, "{report}");
    let check = run(&saved(&format!("glide-publish-{case}")), &["check"]);
    assert_eq!(check["queues"], json!([]), "{check}");
    for line in lines {
        let location = format!("queues-check: src/publisher.ts:{line} ");
        assert!(
            check["warnings"]
                .as_array()
                .unwrap()
                .iter()
                .any(|note| note.as_str().unwrap().starts_with(&location)),
            "{check}"
        );
    }
}

#[test]
fn broadcast_review_uncertain_named_handler_abstains() {
    assert_publish_warnings("uncertain", &[3], "unmatched-producer");
}

#[test]
fn broadcast_review_excluded_wildcard_warns_at_publish() {
    assert_publish_warnings("excluded", &[3], "unmatched-producer");
}

#[test]
fn broadcast_review_namespace_fields_link_named_handlers() {
    let (edges, report) = reports("fields");
    assert_eq!(report["findings"], json!([]), "{report}");
    assert_eq!(report["diagnostics"], json!([]), "{report}");
    for job in ["instance", "typed", "static"] {
        assert!(
            edges.contains(&format!("src/publisher.ts#{job} -> src/subscriber.ts")),
            "{edges:?}"
        );
    }
}

#[test]
fn broadcast_review_missing_relative_factory_results_warn() {
    assert_publish_warnings("results-missing", &[5, 7, 8], "unresolved queue producer");
}

#[test]
fn broadcast_review_local_wrapper_results_warn() {
    assert_publish_warnings("local", &[7, 9, 14], "unresolved queue producer");
}

#[test]
fn broadcast_review_aggregate_preserves_unresolved_publish_and_subscription_warnings() {
    let report = run(&saved("glide-publish-warnings"), &["check"]);
    assert_eq!(report["queues"], json!([]), "{report}");
    assert_eq!(
        report["warnings"],
        json!([
            "queues-check: src/publisher.ts:6 dynamic or unresolved queue producer",
            "queues-check: src/subscriber.ts:3 dynamic or unresolved queue worker"
        ]),
        "{report}"
    );
}

#[test]
fn broadcast_review_commonjs_wrapper_results_warn() {
    assert_publish_warnings("required", &[6, 8], "unresolved queue producer");
}
