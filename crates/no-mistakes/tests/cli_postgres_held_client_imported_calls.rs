use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

const RULE: &str = no_mistakes::codebase::rules::postgres_held_client::RULE_ID;

#[test]
fn postgres_held_client_imported_calls_json_matches_snapshot() {
    assert_eq!(RULE, "postgres-held-client-imported-calls");
    let receives = rules_path(RULE, "fixture", "imported-helper-receives-pool");
    let closes_over = rules_path(RULE, "fixture", "imported-helper-closes-over-pool");
    let reexported = rules_path(RULE, "fixture", "reexported-helper");
    let transitive = rules_path(RULE, "fixture", "transitive-helper");
    let extra_modules = rules_path(RULE, "fixture", "extra-modules");
    let suppression = rules_path(RULE, "fixture", "suppression");
    let same_file = rules_path(RULE, "fixture", "same-file-helper");
    let different_pool = rules_path(RULE, "fixture", "different-pool");
    let uses_client = rules_path(RULE, "fixture", "helper-uses-client");
    let after_tx = rules_path(RULE, "fixture", "after-transaction");
    let package_helper = rules_path(RULE, "fixture", "package-helper");
    let unconfigured = rules_path(RULE, "fixture", "unconfigured-helper");
    let recursive = rules_path(RULE, "fixture", "recursive-helper");

    let reports = assert_saved_fixture_report(
        "postgres_held_client_imported_calls",
        &[
            (
                "imported_helper_receives_pool",
                receives.clone(),
                receives.join(".no-mistakes.yml"),
            ),
            (
                "default_off",
                receives.clone(),
                receives.join("default.yml"),
            ),
            (
                "imported_helper_closes_over_pool",
                closes_over.clone(),
                closes_over.join(".no-mistakes.yml"),
            ),
            (
                "reexported_helper",
                reexported.clone(),
                reexported.join(".no-mistakes.yml"),
            ),
            (
                "transitive_helper",
                transitive.clone(),
                transitive.join(".no-mistakes.yml"),
            ),
            (
                "extra_modules",
                extra_modules.clone(),
                extra_modules.join(".no-mistakes.yml"),
            ),
            (
                "suppression",
                suppression.clone(),
                suppression.join(".no-mistakes.yml"),
            ),
            (
                "same_file_helper",
                same_file.clone(),
                same_file.join(".no-mistakes.yml"),
            ),
            (
                "different_pool",
                different_pool.clone(),
                different_pool.join(".no-mistakes.yml"),
            ),
            (
                "helper_uses_client",
                uses_client.clone(),
                uses_client.join(".no-mistakes.yml"),
            ),
            (
                "after_transaction",
                after_tx.clone(),
                after_tx.join(".no-mistakes.yml"),
            ),
            (
                "package_helper",
                package_helper.clone(),
                package_helper.join(".no-mistakes.yml"),
            ),
            (
                "unconfigured_helper",
                unconfigured.clone(),
                unconfigured.join(".no-mistakes.yml"),
            ),
            (
                "recursive_helper",
                recursive.clone(),
                recursive.join(".no-mistakes.yml"),
            ),
        ],
        &[],
        &["--include-suppressed"],
    );

    for case in [
        "imported_helper_receives_pool",
        "imported_helper_closes_over_pool",
        "reexported_helper",
        "transitive_helper",
        "extra_modules",
    ] {
        let report = &reports[case];
        assert_eq!(report["exitCode"], 1, "{case} should report");
        let rules = report["report"]["rules"].as_array().unwrap();
        assert_eq!(rules.len(), 1, "{case} should have 1 finding");
        assert_eq!(rules[0]["rule"], RULE);
        assert_eq!(rules[0]["target"], "held-pool-query");
    }

    let suppressed = &reports["suppression"];
    assert_eq!(suppressed["exitCode"], 0);
    assert_eq!(suppressed["report"]["rules"], serde_json::json!([]));
    assert_eq!(
        suppressed["report"]["suppressed"].as_array().unwrap().len(),
        3
    );

    for quiet in [
        "default_off",
        "same_file_helper",
        "different_pool",
        "helper_uses_client",
        "after_transaction",
        "package_helper",
        "unconfigured_helper",
        "recursive_helper",
    ] {
        let report = &reports[quiet];
        assert_eq!(report["exitCode"], 0, "{quiet} should be quiet");
        assert_eq!(
            report["report"]["rules"],
            serde_json::json!([]),
            "{quiet} should have no findings"
        );
    }
}
