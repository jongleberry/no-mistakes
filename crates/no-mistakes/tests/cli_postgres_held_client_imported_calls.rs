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
    let same_file_pools = rules_path(RULE, "fixture", "same-file-helper-pools");
    let shadowing = rules_path(RULE, "fixture", "same-file-helper-shadowing");
    let different_pool = rules_path(RULE, "fixture", "different-pool");
    let uses_client = rules_path(RULE, "fixture", "helper-uses-client");
    let after_tx = rules_path(RULE, "fixture", "after-transaction");
    let package_helper = rules_path(RULE, "fixture", "package-helper");
    let unconfigured = rules_path(RULE, "fixture", "unconfigured-helper");
    let recursive = rules_path(RULE, "fixture", "recursive-helper");
    let wildcard_barrel = rules_path(RULE, "fixture", "wildcard-barrel");
    let renamed_helper = rules_path(RULE, "fixture", "renamed-helper-export");
    let bound_helper = rules_path(RULE, "fixture", "bound-helper");
    let unused_generator = rules_path(RULE, "fixture", "unused-generator");
    let relative_collision = rules_path(RULE, "fixture", "relative-helper-collision");
    let unparseable_helper = rules_path(RULE, "fixture", "unparseable-helper");
    let connect_passed = rules_path(RULE, "fixture", "connect-release-passed-pool");
    let connect_after = rules_path(RULE, "fixture", "connect-release-after-finally");
    let pool_factory = rules_path(RULE, "fixture", "imported-pool-factory");
    let ext_fetch = rules_path(RULE, "fixture", "imported-external-fetch");
    let ext_module = rules_path(RULE, "fixture", "imported-external-module");
    let ext_unawaited = rules_path(RULE, "fixture", "imported-external-unawaited");
    let same_file_ext = rules_path(RULE, "fixture", "same-file-external-fetch");
    let identity = rules_path(RULE, "fixture", "checkout-identity");
    let receivers = rules_path(RULE, "fixture", "open-receivers");
    let mapper = rules_path(RULE, "fixture", "mapper-suspension");
    let saved = rules_path(RULE, "fixture", "saved-joins");
    let identifiers = rules_path(RULE, "fixture", "returned-identifier");
    let combinators = rules_path(RULE, "fixture", "returned-combinators");
    let operands = rules_path(RULE, "fixture", "release-operands");
    let replacement_update = rules_path(RULE, "fixture", "replacement-update");
    let fresh_releases = rules_path(RULE, "fixture", "fresh-releases");
    let shadowed = rules_path(RULE, "fixture", "shadowed-fresh-release");
    let iterations = rules_path(RULE, "fixture", "later-iterations");
    let flow_shapes = rules_path(RULE, "fixture", "flow-shapes");
    let hidden = rules_path(RULE, "fixture", "hidden-conditions");
    let correlated = rules_path(RULE, "fixture", "correlated-branch-aliases");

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
                "same_file_helper_pools",
                same_file_pools.clone(),
                same_file_pools.join(".no-mistakes.yml"),
            ),
            (
                "same_file_helper_shadowing",
                shadowing.clone(),
                shadowing.join(".no-mistakes.yml"),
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
            (
                "wildcard_barrel",
                wildcard_barrel.clone(),
                wildcard_barrel.join(".no-mistakes.yml"),
            ),
            (
                "renamed_helper_export",
                renamed_helper.clone(),
                renamed_helper.join(".no-mistakes.yml"),
            ),
            (
                "bound_helper",
                bound_helper.clone(),
                bound_helper.join(".no-mistakes.yml"),
            ),
            (
                "unused_generator",
                unused_generator.clone(),
                unused_generator.join(".no-mistakes.yml"),
            ),
            (
                "relative_helper_collision",
                relative_collision.clone(),
                relative_collision.join(".no-mistakes.yml"),
            ),
            (
                "unparseable_helper",
                unparseable_helper.clone(),
                unparseable_helper.join(".no-mistakes.yml"),
            ),
            (
                "connect_release_passed_pool",
                connect_passed.clone(),
                connect_passed.join(".no-mistakes.yml"),
            ),
            (
                "connect_release_after_finally",
                connect_after.clone(),
                connect_after.join(".no-mistakes.yml"),
            ),
            (
                "imported_pool_factory",
                pool_factory.clone(),
                pool_factory.join(".no-mistakes.yml"),
            ),
            (
                "imported_external_fetch",
                ext_fetch.clone(),
                ext_fetch.join(".no-mistakes.yml"),
            ),
            (
                "imported_external_module",
                ext_module.clone(),
                ext_module.join(".no-mistakes.yml"),
            ),
            (
                "imported_external_module_allowed",
                ext_module.clone(),
                ext_module.join("allow.yml"),
            ),
            (
                "imported_external_unawaited",
                ext_unawaited.clone(),
                ext_unawaited.join(".no-mistakes.yml"),
            ),
            (
                "same_file_external_fetch",
                same_file_ext.clone(),
                same_file_ext.join(".no-mistakes.yml"),
            ),
            (
                "checkout_identity",
                identity.clone(),
                identity.join(".no-mistakes.yml"),
            ),
            (
                "open_receivers",
                receivers.clone(),
                receivers.join(".no-mistakes.yml"),
            ),
            (
                "mapper_suspension",
                mapper.clone(),
                mapper.join(".no-mistakes.yml"),
            ),
            (
                "returned_identifier",
                identifiers.clone(),
                identifiers.join(".no-mistakes.yml"),
            ),
            (
                "returned_combinators",
                combinators.clone(),
                combinators.join(".no-mistakes.yml"),
            ),
            ("saved_joins", saved.clone(), saved.join(".no-mistakes.yml")),
            (
                "release_operands",
                operands.clone(),
                operands.join(".no-mistakes.yml"),
            ),
            (
                "replacement_update",
                replacement_update.clone(),
                replacement_update.join(".no-mistakes.yml"),
            ),
            (
                "fresh_releases",
                fresh_releases.clone(),
                fresh_releases.join(".no-mistakes.yml"),
            ),
            (
                "shadowed_fresh_release",
                shadowed.clone(),
                shadowed.join(".no-mistakes.yml"),
            ),
            (
                "later_iterations",
                iterations.clone(),
                iterations.join(".no-mistakes.yml"),
            ),
            (
                "flow_shapes",
                flow_shapes.clone(),
                flow_shapes.join(".no-mistakes.yml"),
            ),
            (
                "hidden_conditions",
                hidden.clone(),
                hidden.join(".no-mistakes.yml"),
            ),
            (
                "correlated_branch_aliases",
                correlated.clone(),
                correlated.join(".no-mistakes.yml"),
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
        "wildcard_barrel",
        "renamed_helper_export",
        "bound_helper",
        "connect_release_passed_pool",
        "imported_pool_factory",
        "same_file_helper",
        "open_receivers",
    ] {
        let report = &reports[case];
        assert_eq!(report["exitCode"], 1, "{case} should report");
        let rules = report["report"]["rules"].as_array().unwrap();
        assert_eq!(rules.len(), 1, "{case} should have 1 finding");
        assert_eq!(rules[0]["rule"], RULE);
        assert_eq!(rules[0]["target"], "held-pool-query");
    }

    for ext_case in ["imported_external_fetch", "imported_external_module"] {
        let report = &reports[ext_case];
        assert_eq!(report["exitCode"], 1, "{ext_case} should report");
        let rules = report["report"]["rules"].as_array().unwrap();
        assert_eq!(rules.len(), 2, "{ext_case} should have 2 findings");
        for finding in rules {
            assert_eq!(finding["rule"], RULE);
            assert_eq!(finding["target"], "external-call");
        }
    }

    let flow_shapes = &reports["flow_shapes"];
    assert_eq!(flow_shapes["exitCode"], 1);
    assert_eq!(flow_shapes["report"]["rules"].as_array().unwrap().len(), 78);

    let hidden = reports["hidden_conditions"]["report"]["rules"]
        .as_array()
        .unwrap();
    let lines: Vec<_> = hidden
        .iter()
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect();
    assert_eq!(lines, [12, 24, 36, 48, 60, 72]);

    let correlated = &reports["correlated_branch_aliases"];
    assert_eq!(correlated["exitCode"], 1);
    let correlated_rules = correlated["report"]["rules"].as_array().unwrap();
    assert_eq!(correlated_rules.len(), 5);
    assert!(
        correlated_rules
            .iter()
            .all(|finding| finding["target"] == "external-call" && finding["rule"] == RULE),
        "{correlated_rules:?}"
    );
    let correlated_lines = correlated_rules
        .iter()
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(correlated_lines, [111, 149, 185, 32, 50]);

    let same_file_ext = &reports["same_file_external_fetch"];
    assert_eq!(same_file_ext["exitCode"], 1);
    let same_file_ext_rules = same_file_ext["report"]["rules"].as_array().unwrap();
    assert_eq!(same_file_ext_rules.len(), 1);
    assert_eq!(same_file_ext_rules[0]["rule"], RULE);
    assert_eq!(same_file_ext_rules[0]["target"], "external-call");

    let helper_pools = &reports["same_file_helper_pools"];
    assert_eq!(helper_pools["exitCode"], 1);
    let helper_pool_rules = helper_pools["report"]["rules"].as_array().unwrap();
    assert_eq!(helper_pool_rules.len(), 4);
    assert_eq!(
        helper_pool_rules
            .iter()
            .filter(|finding| finding["target"] == "held-pool-query")
            .count(),
        3
    );
    assert_eq!(
        helper_pool_rules
            .iter()
            .filter(|finding| finding["target"] == "external-call")
            .count(),
        1
    );

    let shadowing = &reports["same_file_helper_shadowing"];
    assert_eq!(shadowing["exitCode"], 1);
    let shadowing_rules = shadowing["report"]["rules"].as_array().unwrap();
    assert_eq!(shadowing_rules.len(), 8);
    assert!(shadowing_rules
        .iter()
        .all(|finding| finding["target"] == "held-pool-query"));

    let suppressed = &reports["suppression"];
    assert_eq!(suppressed["exitCode"], 0);
    assert_eq!(suppressed["report"]["rules"], serde_json::json!([]));
    assert_eq!(
        suppressed["report"]["suppressed"].as_array().unwrap().len(),
        3
    );

    for quiet in [
        "default_off",
        "different_pool",
        "helper_uses_client",
        "after_transaction",
        "package_helper",
        "unconfigured_helper",
        "recursive_helper",
        "unused_generator",
        "relative_helper_collision",
        "connect_release_after_finally",
        "imported_external_module_allowed",
        "imported_external_unawaited",
    ] {
        let report = &reports[quiet];
        assert_eq!(report["exitCode"], 0, "{quiet} should be quiet");
        assert_eq!(
            report["report"]["rules"],
            serde_json::json!([]),
            "{quiet} should have no findings"
        );
    }

    let unparseable = &reports["unparseable_helper"];
    assert_eq!(
        unparseable["exitCode"], 1,
        "unparseable_helper must fail incomplete check"
    );
    let incomplete = unparseable["report"]["incomplete"].as_array().unwrap();
    assert_eq!(incomplete.len(), 1);
    assert_eq!(incomplete[0]["consumer"], RULE);
    assert_eq!(incomplete[0]["file"], "src/order-lines.ts");
}

#[test]
fn postgres_held_client_captured_write_json_matches_snapshot() {
    let reports = single_case("captured_write");
    let rules = reports["captured_write"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(rules.len(), 25);
}

#[test]
fn postgres_held_client_binding_scopes_json_matches_snapshot() {
    let reports = single_case("binding_scopes");
    let rules = reports["binding_scopes"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(rules.len(), 30);
}

#[test]
fn postgres_held_client_release_matching_json_matches_snapshot() {
    let reports = single_case("release_matching");
    let helpers: Vec<_> = reports["release_matching"]["report"]["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["import"].as_str().unwrap())
        .collect();
    assert_eq!(
        helpers,
        ["finish", "finishAudit", "finishShadow", "queryOnly"]
    );
}

#[test]
fn postgres_held_client_promise_paths_json_matches_snapshot() {
    let cases = [
        "promise-paths",
        "branch-small",
        "branch-cost",
        "summary-windows",
    ]
    .map(|case| {
        let root = rules_path(RULE, "fixture", case);
        (case, root.clone(), root.join(".no-mistakes.yml"))
    });
    assert_saved_fixture_report("postgres_held_client_promise_paths", &cases, &[], &[]);
}

#[test]
fn postgres_held_client_ordered_initializers_json_matches_snapshot() {
    let reports = single_case("ordered_initializers");
    let findings = reports["ordered_initializers"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(findings.len(), 8);
}

#[test]
fn postgres_held_client_projection_and_release_json_matches_snapshot() {
    let cases = ["branch-work", "helper-arguments", "projected-reads"].map(|case| {
        let root = rules_path(RULE, "fixture", case);
        (case, root.clone(), root.join(".no-mistakes.yml"))
    });
    let snapshot = "postgres_held_client_projection_and_release";
    assert_saved_fixture_report(snapshot, &cases, &[], &[]);
}

fn single_case(case: &str) -> serde_json::Value {
    let root = rules_path(RULE, "fixture", &case.replace('_', "-"));
    let cases = [(case, root.clone(), root.join(".no-mistakes.yml"))];
    assert_saved_fixture_report(&format!("postgres_held_client_{case}"), &cases, &[], &[])
}

#[test]
fn postgres_held_client_guard_paths_json_matches_snapshot() {
    single_case("native_sqlx");
    single_case("pool_origins");
    single_case("scoped_sqlx");
    let reports = single_case("guard_paths");
    let findings = reports["guard_paths"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(findings.len(), 12);
    let local = single_case("local_release");
    let rules = local["local_release"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(rules.len(), 4);
}
