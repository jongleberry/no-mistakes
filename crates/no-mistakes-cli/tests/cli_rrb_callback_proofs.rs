use super::super::super::check_json_snapshot::{assert_saved_fixture, assert_saved_fixture_report};
use super::rule;

#[test]
fn query_reached_per_item_callback_init_paths_check_json_snapshot() {
    assert_saved_fixture(
        "query_reached_per_item_callback_init_paths",
        &[
            rule(
                "sibling",
                "query-reached-per-item/callback-init-sibling",
                ".no-mistakes.yml",
            ),
            rule(
                "workspace",
                "query-reached-per-item/callback-init-workspace",
                ".no-mistakes.yml",
            ),
            rule(
                "awaited",
                "query-reached-per-item/callback-init-awaited",
                ".no-mistakes.yml",
            ),
        ],
    );
}

#[test]
fn query_reached_per_item_callback_alias_proofs_check_json_snapshot() {
    assert_saved_fixture(
        "query_reached_per_item_callback_alias_proofs",
        &[
            rule(
                "aliases",
                "query-reached-per-item/callback-receiver-aliases",
                ".no-mistakes.yml",
            ),
            rule(
                "conditionals",
                "query-reached-per-item/callback-conditional-bindings",
                ".no-mistakes.yml",
            ),
            rule(
                "nullish",
                "query-reached-per-item/callback-receiver-nullish",
                ".no-mistakes.yml",
            ),
        ],
    );
}

#[test]
fn query_reached_per_item_callback_namespace_and_thenables_check_json_snapshot() {
    assert_saved_fixture(
        "query_reached_per_item_callback_namespace_and_thenables",
        &[
            rule(
                "star_namespace",
                "query-reached-per-item/callback-star-namespace",
                ".no-mistakes.yml",
            ),
            rule(
                "await_thenables",
                "query-reached-per-item/callback-await-thenables",
                ".no-mistakes.yml",
            ),
        ],
    );
}

#[test]
fn query_reached_per_item_callback_followups_check_json_snapshot() {
    assert_saved_fixture(
        "query_reached_per_item_callback_followups",
        &[
            rule(
                "sync_vs_deferred",
                "query-reached-per-item/callback-init-sync-vs-deferred",
                ".no-mistakes.yml",
            ),
            rule(
                "literal_ternary",
                "query-reached-per-item/callback-literal-ternary",
                ".no-mistakes.yml",
            ),
            rule(
                "star_cycle",
                "query-reached-per-item/callback-star-cycle",
                ".no-mistakes.yml",
            ),
            rule(
                "test_helpers",
                "query-reached-per-item/callback-init-test-helpers",
                ".no-mistakes.yml",
            ),
        ],
    );
}

#[test]
fn query_reached_per_item_typed_forwarding_check_json_snapshot() {
    let cases = [rule(
        "typed_forwarding",
        "query-reached-per-item/typed-forwarding-fixture",
        ".no-mistakes.yml",
    )];
    let report =
        assert_saved_fixture_report("query_reached_per_item_typed_forwarding", &cases, &[], &[]);
    let findings = report["typed_forwarding"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert!(findings
        .iter()
        .any(|finding| finding["sourceLine"] == "walk(writeCache)"));
    assert!(findings
        .iter()
        .any(|finding| finding["line"] == 6 && finding["import"] == "executor"));
    assert!(findings
        .iter()
        .any(|finding| finding["line"] == 62 && finding["import"] == "run"));
    assert!(!findings.iter().any(|finding| {
        matches!(
            finding["sourceLine"].as_str(),
            Some("await typedLeaf(executor)")
                | Some("await forwardTyped(executor)")
                | Some("walk(make())")
                | Some("walk(shadowed)")
                | Some("walk(reassigned)")
                | Some("walk(mixed)")
                | Some("walk(console.log)")
                | Some("walk(log)")
                | Some("walk(chosen)")
                | Some("walk(console?.log)")
                | Some("walk(log ?? console.log)")
                | Some("walk(log || console.log)")
                | Some("walk(flag && console.log)")
                | Some("walk(fourth)")
                | Some("await selected(run)")
                | Some("await forwardMaybe(flag, run)")
        )
    }));
}

#[test]
fn query_reached_per_item_typed_forwarding_suppressed_check_json_snapshot() {
    let cases = [rule(
        "typed_forwarding_suppressed",
        "query-reached-per-item/typed-forwarding-suppressed",
        ".no-mistakes.yml",
    )];
    let report = assert_saved_fixture_report(
        "query_reached_per_item_typed_forwarding_suppressed",
        &cases,
        &[],
        &[],
    );
    let findings = report["typed_forwarding_suppressed"]["report"]["rules"]
        .as_array()
        .unwrap();
    let lines: Vec<_> = findings
        .iter()
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect();
    // Control 1: caller that loops over the excused helper (line 58).
    // Control 2: undirected chain reports once, at the leaf loop (line 65).
    assert_eq!(lines, [58, 65]);
    assert!(
        report["typed_forwarding_suppressed"]["report"]["advisories"]
            .as_array()
            .unwrap()
            .is_empty()
    );
}

#[test]
fn query_reached_per_item_chunk_mapper_results_check_json_snapshot() {
    assert_saved_fixture(
        "query_reached_per_item_chunk_mapper_results",
        &[rule(
            "mapper_results",
            "query-reached-per-item/bounded-shapes/chunk-mapper-results",
            ".no-mistakes.yml",
        )],
    );
}

#[test]
fn query_reached_per_item_startup_defaults_check_json_snapshot() {
    let cases = [
        "default-reused",
        "init-suspended",
        "init-sibling",
        "init-deferred",
        "init-getter",
        "init-static-call",
        "init-runtime-call",
        "init-eager-order",
        "init-dynamic-order",
        "init-bin-entry",
        "default-literal",
        "default-correlated",
        "default-escapes",
    ]
    .map(|name| {
        rule(
            name,
            &format!("query-reached-per-item/{name}"),
            ".no-mistakes.yml",
        )
    });
    assert_saved_fixture("query_reached_per_item_startup_defaults", &cases);
}

#[test]
fn query_reached_per_item_callback_counted_check_json_snapshot() {
    assert_saved_fixture(
        "query_reached_per_item_callback_counted",
        &[rule(
            "counted",
            "query-reached-per-item/callback-counted",
            ".no-mistakes.yml",
        )],
    );
}
