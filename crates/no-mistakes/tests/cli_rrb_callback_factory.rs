use super::super::super::check_json_snapshot::assert_saved_fixture;
use super::rule;

#[test]
fn query_reached_per_item_callback_factory_check_json_snapshot() {
    let fixture = "query-reached-per-item/callback-factory-fixture";
    assert_saved_fixture(
        "query_reached_per_item_callback_factory",
        &[rule("callbacks", fixture, ".no-mistakes.yml")],
    );
}

#[test]
fn query_reached_per_item_callback_factory_review_check_json_snapshot() {
    let fixture = "query-reached-per-item/callback-factory-review";
    assert_saved_fixture(
        "query_reached_per_item_callback_factory_review",
        &[rule("callbacks", fixture, ".no-mistakes.yml")],
    );
}

#[test]
fn query_reached_per_item_callback_nullish_import_check_json_snapshot() {
    let fixture = "query-reached-per-item/callback-nullish-import";
    assert_saved_fixture(
        "query_reached_per_item_callback_nullish_import",
        &[rule("callbacks", fixture, ".no-mistakes.yml")],
    );
}

#[test]
fn query_reached_per_item_callback_nullish_uncertain_check_json_snapshot() {
    let fixture = "query-reached-per-item/callback-nullish-uncertain";
    assert_saved_fixture(
        "query_reached_per_item_callback_nullish_uncertain",
        &[rule("callbacks", fixture, ".no-mistakes.yml")],
    );
}

#[test]
fn query_reached_per_item_callback_nullish_branches_check_json_snapshot() {
    let fixture = "query-reached-per-item/callback-nullish-branches";
    assert_saved_fixture(
        "query_reached_per_item_callback_nullish_branches",
        &[rule("callbacks", fixture, ".no-mistakes.yml")],
    );
}

#[test]
fn query_reached_per_item_callback_short_circuit_check_json_snapshot() {
    let fixture = "query-reached-per-item/callback-short-circuit";
    assert_saved_fixture(
        "query_reached_per_item_callback_short_circuit",
        &[rule("callbacks", fixture, ".no-mistakes.yml")],
    );
}

#[test]
fn query_reached_per_item_callback_value_proof_check_json_snapshot() {
    let fixture = "query-reached-per-item/callback-value-proof";
    assert_saved_fixture(
        "query_reached_per_item_callback_value_proof",
        &[rule("callbacks", fixture, ".no-mistakes.yml")],
    );
}

#[test]
fn query_reached_per_item_callback_resolution_boundaries_check_json_snapshot() {
    let fixture = "query-reached-per-item/callback-resolution-boundaries";
    assert_saved_fixture(
        "query_reached_per_item_callback_resolution_boundaries",
        &[rule("callbacks", fixture, ".no-mistakes.yml")],
    );
}

#[test]
fn query_reached_per_item_callback_awaited_branches_check_json_snapshot() {
    let fixture = "query-reached-per-item/callback-awaited-branches";
    assert_saved_fixture(
        "query_reached_per_item_callback_awaited_branches",
        &[rule("callbacks", fixture, ".no-mistakes.yml")],
    );
}

#[test]
fn query_reached_per_item_callback_awaited_dispatch_check_json_snapshot() {
    let fixture = "query-reached-per-item/callback-awaited-dispatch";
    assert_saved_fixture(
        "query_reached_per_item_callback_awaited_dispatch",
        &[rule("callbacks", fixture, ".no-mistakes.yml")],
    );
}

#[test]
fn query_reached_per_item_callback_awaited_member_selector_check_json_snapshot() {
    let fixture = "query-reached-per-item/callback-awaited-member-selector";
    let promise = "query-reached-per-item/callback-awaited-promise-fallback";
    let override_fixture = "query-reached-per-item/callback-await-promise-override";
    assert_saved_fixture(
        "query_reached_per_item_callback_awaited_member_selector",
        &[
            rule("callbacks", fixture, ".no-mistakes.yml"),
            rule("promise_fallback", promise, ".no-mistakes.yml"),
            rule("promise_override", override_fixture, ".no-mistakes.yml"),
        ],
    );
}

#[test]
fn query_reached_per_item_forwarded_suppression_check_json_snapshot() {
    let dir = "query-reached-per-item/forwarded-executor";
    let reports = super::super::super::check_json_snapshot::assert_saved_fixture_report(
        "query_reached_per_item_forwarded_suppression",
        &[rule("forwarded", dir, ".no-mistakes.yml")],
        &[],
        &["--include-suppressed"],
    );
    let records = reports["forwarded"]["report"]["suppressed"]
        .as_array()
        .unwrap();
    assert_eq!(
        records.iter().filter(|record| record["line"] == 58).count(),
        1
    );
    for line in [53, 54] {
        assert!(records
            .iter()
            .any(|record| record["line"] == line && record["directive"]["line"] == 8));
    }
}

#[test]
fn query_reached_per_item_outer_routes_check_json_snapshot() {
    let dir = "query-reached-per-item/forwarded-executor-routes";
    let reports = super::super::super::check_json_snapshot::assert_saved_fixture_report(
        "query_reached_per_item_outer_routes",
        &[rule("routes", dir, ".no-mistakes.yml")],
        &[],
        &["--include-suppressed"],
    );
    let report = &reports["routes"]["report"];
    let mut lines = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["line"].as_u64().unwrap())
        .collect::<Vec<_>>();
    lines.sort_unstable();
    assert_eq!(
        lines,
        [
            11, 19, 41, 42, 42, 50, 58, 71, 81, 85, 123, 131, 157, 167, 167, 199, 212, 217, 233,
            237, 253
        ]
    );
    assert_eq!(report["advisories"][0]["line"], 41);
    let records = report["suppressed"].as_array().unwrap();
    for occurrence in [1, 2] {
        let suffix = format!("(occurrence {occurrence})");
        assert!(
            records
                .iter()
                .any(|item| item["line"] == 168
                    && item["reason"].as_str().unwrap().ends_with(&suffix))
        );
    }
    for line in [23, 80, 103, 111, 149, 184, 188, 206, 229, 257] {
        assert!(records
            .iter()
            .any(|item| item["line"] == line && item["sourceFile"] == "pages.mts"));
    }
    assert!(records
        .iter()
        .any(|item| item["line"] == 25 && item["directive"]["line"] == 24));
}

#[test]
fn query_reached_per_item_capped_routes_check_json_snapshot() {
    let dir = "query-reached-per-item/forwarded-executor-capped";
    let reports = super::super::super::check_json_snapshot::assert_saved_fixture_report(
        "query_reached_per_item_capped_routes",
        &[
            rule("default", dir, ".no-mistakes.yml"),
            rule("exempt", dir, "capped.yml"),
        ],
        &[],
        &["--include-suppressed"],
    );
    let mut lines = reports["default"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["line"].as_u64().unwrap())
        .collect::<Vec<_>>();
    lines.sort_unstable();
    assert_eq!(lines, [14, 28]);
    assert!(reports["exempt"]["report"]["rules"]
        .as_array()
        .unwrap()
        .is_empty());
}

#[test]
fn query_reached_per_item_fallback_default_targets_check_json_snapshot() {
    let dir = "query-reached-per-item/fallback-default-targets";
    let reports = super::super::super::check_json_snapshot::assert_saved_fixture_report(
        "query_reached_per_item_fallback_default_targets",
        &[rule("fallback", dir, ".no-mistakes.yml")],
        &[],
        &["--include-suppressed"],
    );
    let report = &reports["fallback"]["report"];
    let mut rules = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| {
            (
                item["file"].as_str().unwrap().to_owned(),
                item["line"].as_u64().unwrap(),
            )
        })
        .collect::<Vec<_>>();
    rules.sort();
    assert_eq!(
        rules,
        vec![
            ("fallback-client.mts".to_owned(), 5),
            ("routes.mts".to_owned(), 15),
            ("routes.mts".to_owned(), 47),
            ("routes.mts".to_owned(), 77),
            ("routes.mts".to_owned(), 94),
            ("routes.mts".to_owned(), 101),
            ("routes.mts".to_owned(), 126),
            ("routes.mts".to_owned(), 134),
            ("routes.mts".to_owned(), 152),
            ("routes.mts".to_owned(), 166),
            // The left arm can be an object with no page.
            ("routes.mts".to_owned(), 180),
        ]
    );
    let mut suppressed = report["suppressed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["line"].as_u64().unwrap())
        .collect::<Vec<_>>();
    suppressed.sort_unstable();
    assert_eq!(suppressed, [24, 34, 60, 64, 93, 114, 130, 138]);
}

#[test]
fn query_reached_per_item_bound_spread_check_json_snapshot() {
    assert_saved_fixture(
        "query_reached_per_item_bound_spread",
        &[rule(
            "spread",
            "query-reached-per-item/bound-spread",
            ".no-mistakes.yml",
        )],
    );
}
