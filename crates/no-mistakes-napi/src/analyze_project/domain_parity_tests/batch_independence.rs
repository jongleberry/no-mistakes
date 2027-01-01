//! A report's result is the one of its separate call, whatever else is in the batch.

use super::*;

mod batch_independence_checks;

type SeparateCall = fn(Value) -> napi::Result<String>;

fn fixture_project() -> (tempfile::TempDir, PathBuf) {
    let fixture = no_mistakes::test_support::materialize_gitignore_fixture(
        "analyze-project-batch-independence",
    );
    let root =
        no_mistakes::codebase::ts_resolver::normalize_path(&fixture.path().canonicalize().unwrap());
    (fixture, root)
}

fn batch(root: &Path, config: &str, reports: Vec<Value>) -> Vec<Value> {
    report_results(
        &analyze_project_json_impl(json!({"root": root, "config": config, "reports": reports}))
            .unwrap(),
    )
}

fn separate(root: &Path, config: &str, call: SeparateCall, report: &Value) -> Value {
    let mut options = report.clone();
    let map = options.as_object_mut().unwrap();
    map.remove("type");
    map.insert("root".into(), json!(root));
    map.insert("config".into(), json!(config));
    parse_json(call(options).unwrap())
}

fn check_alone(root: &Path, config: &str) -> Value {
    separate(
        root,
        config,
        crate::check_json_impl,
        &json!({"type": "check"}),
    )
}

fn domain_reports() -> Vec<(SeparateCall, Value)> {
    let server = "api/server.ts";
    vec![
        (crate::queues_json_impl, json!({"type": "queues"})),
        (crate::queue_edges_json_impl, json!({"type": "queueEdges"})),
        (
            crate::queue_related_json_impl,
            json!({"type": "queueRelated", "files": ["api/queue.ts"], "direction": "deps"}),
        ),
        (crate::queue_check_json_impl, json!({"type": "queueCheck"})),
        (
            crate::server_routes_json_impl,
            json!({"type": "serverRoutes"}),
        ),
        (
            crate::server_route_list_json_impl,
            json!({"type": "serverRouteList"}),
        ),
        (
            crate::server_route_list_json_impl,
            json!({"type": "serverRouteList", "includeDiagnostics": true}),
        ),
        (
            crate::server_route_edges_json_impl,
            json!({"type": "serverRouteEdges"}),
        ),
        (
            crate::server_route_edges_json_impl,
            json!({"type": "serverRouteEdges", "includeDiagnostics": true}),
        ),
        (
            crate::server_route_related_json_impl,
            json!({"type": "serverRouteRelated", "roots": [server], "direction": "deps"}),
        ),
        (
            crate::server_route_related_json_impl,
            json!({"type": "serverRouteRelated", "roots": [server], "direction": "deps", "includeDiagnostics": true}),
        ),
        (
            crate::server_contracts_json_impl,
            json!({"type": "serverContracts"}),
        ),
        (
            crate::react_analyze_json_impl,
            json!({"type": "reactAnalyze"}),
        ),
        (
            crate::react_check_json_impl,
            json!({"type": "reactCheck", "assertNoFetch": true}),
        ),
        (
            crate::react_usages_json_impl,
            json!({"type": "reactUsages", "target": "web/app/orders-button.tsx"}),
        ),
    ]
}

#[test]
fn domain_reports_next_to_check_equal_their_separate_calls() {
    let (_fixture, root) = fixture_project();
    for config in [
        "no-rules.yml",
        "text-rule.yml",
        "narrow-rule.yml",
        "graph-rule.yml",
    ] {
        let check = check_alone(&root, config);
        let mut all = vec![json!({"type": "check"})];
        for (call, report) in domain_reports() {
            let expected = separate(&root, config, call, &report);
            assert!(
                expected.as_array().is_none_or(|rows| !rows.is_empty())
                    || report["type"] == "queueCheck",
                "the fixture must exercise {report}"
            );
            let results = batch(
                &root,
                config,
                vec![json!({"type": "check"}), report.clone()],
            );
            assert_eq!(results[0], check, "{config}: check next to {report}");
            assert_eq!(results[1], expected, "{config}: {report}");
            all.push(report);
        }
        no_mistakes::ast::begin_parse_count(&root);
        let together = batch(&root, config, all);
        let counts = no_mistakes::ast::finish_parse_count(&root);
        assert_eq!(together[0], check, "{config}");
        for ((call, report), actual) in domain_reports().into_iter().zip(&together[1..]) {
            assert_eq!(
                actual,
                &separate(&root, config, call, &report),
                "{config}: {report}"
            );
        }
        assert!(
            counts.contains_key(&root.join("api/queue.ts")),
            "{counts:#?}"
        );
        // Queue and server reports read the runner config a second time for the
        // test scope, also without `check`. No other file is parsed twice.
        let runner_config = root.join("vitest.config.ts");
        assert!(
            counts
                .iter()
                .all(|(path, count)| *count == 1 || (path == &runner_config && *count == 2)),
            "{config}: {counts:#?}"
        );
    }
}

#[test]
fn domain_reports_ignore_explicit_targets_of_other_reports() {
    let (_fixture, root) = fixture_project();
    let ignored = "local/queue.ts";
    for target in [
        json!({"type": "dependencies", "files": [ignored], "relationships": ["import"]}),
        json!({"type": "dependents", "files": [ignored]}),
        json!({"type": "symbols", "files": [ignored]}),
        json!({"type": "importUsages", "files": [ignored]}),
    ] {
        for reports in [
            vec![target.clone()],
            vec![target.clone(), json!({"type": "check"})],
        ] {
            let (call, queues) = domain_reports().swap_remove(0);
            let expected = separate(&root, "no-rules.yml", call, &queues);
            let alone = batch(&root, "no-rules.yml", vec![target.clone()]);
            let mut mixed = reports;
            mixed.push(queues);
            let results = batch(&root, "no-rules.yml", mixed.clone());
            assert_eq!(results.last(), Some(&expected), "{mixed:?}");
            assert_eq!(results[0], alone[0], "{mixed:?}");
        }
    }
}

#[test]
fn server_reports_leave_out_skipped_directories_in_every_batch() {
    let (_fixture, root) = fixture_project();
    let routes = json!({"type": "serverRouteList"});
    for (config, expected) in [("graph-rule.yml", true), ("skip-directories.yml", false)] {
        for reports in [
            vec![routes.clone()],
            vec![routes.clone(), json!({"type": "check"})],
        ] {
            let listed = &batch(&root, config, reports)[0];
            let lists = |file: &str| {
                let mut routes = listed.as_array().unwrap().iter();
                routes.any(|route| route["file"] == file)
            };
            assert!(lists("api/server.ts"), "{config}: {listed:#}");
            let generated = lists("api/generated/admin.ts");
            assert_eq!(generated, expected, "{config}: {listed:#}");
        }
    }
}

#[test]
fn configured_clients_match_individual_server_reports() {
    let root = repo_fixture(&["fixtures", "server-routes", "configured-clients"]);
    let reports = vec![
        json!({"type":"serverRoutes"}),
        json!({"type":"serverRouteEdges","includeDiagnostics":true}),
        json!({"type":"serverRouteRelated","roots":["api/items.ts"],"includeDiagnostics":true}),
    ];
    let calls: [SeparateCall; 3] = [
        crate::server_routes_json_impl,
        crate::server_route_edges_json_impl,
        crate::server_route_related_json_impl,
    ];
    let results = batch(&root, ".no-mistakes.yml", reports.clone());
    assert_eq!(results.len(), reports.len());
    for ((result, request), call) in results.iter().zip(&reports).zip(calls) {
        assert_eq!(*result, separate(&root, ".no-mistakes.yml", call, request));
        assert_eq!(result["diagnostics"][0]["file"], "src/unknown.ts");
        assert!(result["edges"]
            .as_array()
            .unwrap()
            .iter()
            .any(|edge| edge["calls"][0]["method"] == "POST" && edge["calls"][1]["line"] == 4));
    }
}
