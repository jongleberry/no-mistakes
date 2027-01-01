use super::{assert_saved_fixture_report, rules_path, RULE};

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
    single_case("imported_values");
    single_case("pool_initializers");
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

#[test]
fn postgres_held_client_possible_owner_survives_uncertainty_policy() {
    let root = rules_path(RULE, "fixture", "pool-origins");
    let cases = ["advise", "ignore"]
        .map(|policy| (policy, root.clone(), root.join(format!("{policy}.yml"))));
    assert_saved_fixture_report("postgres_held_client_possible_owner", &cases, &[], &[]);
}

#[test]
fn postgres_held_client_annotated_aliases_and_method_receivers() {
    let root = rules_path(RULE, "fixture", "owner-aliases");
    let cases = [
        ("report", root.clone(), root.join(".no-mistakes.yml")),
        ("ignore", root.clone(), root.join("ignore.yml")),
    ];
    assert_saved_fixture_report("postgres_held_client_owner_aliases", &cases, &[], &[]);
}

#[test]
fn postgres_held_client_transaction_factories_json_matches_snapshot() {
    let root = rules_path(RULE, "fixture", "transaction-factories");
    let cases = [
        ("configured", root.clone(), root.join(".no-mistakes.yml")),
        (
            "without_option",
            root.clone(),
            root.join("without-option.yml"),
        ),
    ];
    let reports = assert_saved_fixture_report(
        "postgres_held_client_transaction_factories",
        &cases,
        &[],
        &[],
    );
    assert_eq!(reports["without_option"]["exitCode"], 0);
    assert_eq!(
        reports["without_option"]["report"]["rules"],
        serde_json::json!([])
    );
    assert_eq!(reports["configured"]["exitCode"], 1);
    let findings = reports["configured"]["report"]["rules"].as_array().unwrap();
    assert!(findings.iter().any(|f| f["target"] == "external-call"));
    assert!(findings.iter().any(|f| f["target"] == "held-pool-query"));
}

#[test]
fn postgres_held_client_returned_calls_json_matches_snapshot() {
    let reports = single_case("returned_calls");
    let findings = reports["returned_calls"]["report"]["rules"]
        .as_array()
        .unwrap();
    let count = |file: &str| findings.iter().filter(|f| f["file"] == file).count();
    // One for each export of the reported files.
    assert_eq!(count("src/reported.ts"), 23);
    assert_eq!(count("src/own-checkout-reported.ts"), 2);
    assert_eq!(count("src/quiet.ts"), 0);
    assert_eq!(count("src/own-checkout-quiet.ts"), 0);
}

#[test]
fn postgres_held_client_holder_mappers_json_matches_snapshot() {
    let root = rules_path(RULE, "fixture", "holder-mappers");
    let cases = [
        (
            "holder_mappers",
            root.clone(),
            root.join(".no-mistakes.yml"),
        ),
        ("allowed_module", root.clone(), root.join("allow.yml")),
        ("excluded", root.clone(), root.join("exclude.yml")),
        ("one_project", root.clone(), root.join("project.yml")),
    ];
    let reports = assert_saved_fixture_report(
        "postgres_held_client_holder_mappers",
        &cases,
        &[],
        &["--include-suppressed"],
    );
    let count = |case: &str, file: &str| {
        let findings = reports[case]["report"]["rules"].as_array().unwrap();
        findings.iter().filter(|f| f["file"] == file).count()
    };
    // One for each holder, and two for the one that runs its mapper twice.
    assert_eq!(count("holder_mappers", "src/reported.ts"), 26);
    assert_eq!(count("holder_mappers", "src/transaction.ts"), 2);
    assert_eq!(count("holder_mappers", "src/quiet.ts"), 0);
    assert!(count("one_project", "src/reported.ts") > 0);
    assert_eq!(count("one_project", "src/transaction.ts"), 0);
    for case in ["allowed_module", "excluded"] {
        assert_eq!(reports[case]["exitCode"], 0, "{case}: {reports}");
    }
}

#[test]
fn postgres_held_client_helper_below_caller_json_matches_snapshot() {
    let reports = single_case("helper_below_caller");
    let findings = reports["helper_below_caller"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(findings.len(), 22);
    // A configured helper, a configured factory and a pool getter below their
    // callers: one finding each, at the reported function and not at its twin.
    for (file, line) in [
        ("src/below-factory.ts", 5),
        ("src/below-getter.ts", 6),
        ("src/below-helper.ts", 7),
    ] {
        let lines: Vec<_> = findings
            .iter()
            .filter(|finding| finding["file"] == file)
            .map(|finding| finding["line"].as_u64().unwrap())
            .collect();
        assert_eq!(lines, [line], "{file}");
    }
    let reported = findings
        .iter()
        .filter(|finding| finding["file"] == "src/reported.ts");
    assert_eq!(reported.count(), 19);
}

#[test]
fn postgres_held_client_typed_parameters_json_matches_snapshot() {
    let cases = ["typed-parameter-pool", "connect-lookalikes"].map(|case| {
        let root = rules_path(RULE, "fixture", case);
        (case, root.clone(), root.join(".no-mistakes.yml"))
    });
    let reports =
        assert_saved_fixture_report("postgres_held_client_typed_parameters", &cases, &[], &[]);
    let quiet = |file: &str| {
        reports
            .as_object()
            .unwrap()
            .values()
            .flat_map(|case| case["report"]["rules"].as_array().unwrap())
            .all(|finding| finding["file"] != file)
    };
    for file in [
        "src/quiet.ts",
        "src/relative-quiet.ts",
        "src/local-class.ts",
        "src/class-fields.ts",
    ] {
        assert!(quiet(file), "{file}: {reports}");
    }
}

/// `this.pool` and `this.#pool` are pools of their instance.
#[test]
fn postgres_held_client_class_field_pools_json_matches_snapshot() {
    let root = rules_path(RULE, "fixture", "class-field-pool");
    let cases = [(
        "class-field-pool",
        root.clone(),
        root.join(".no-mistakes.yml"),
    )];
    let reports =
        assert_saved_fixture_report("postgres_held_client_class_fields", &cases, &[], &[]);
    let findings = reports["class-field-pool"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert!(
        findings
            .iter()
            .all(|finding| finding["file"] != "src/quiet.ts"
                && finding["file"] != "src/replaced-quiet.ts"),
        "{reports}"
    );
}

#[test]
fn postgres_held_client_rust_scopes_json_matches_snapshot() {
    let reports = single_case("rust_scopes");
    let findings = reports["rust_scopes"]["report"]["rules"]
        .as_array()
        .unwrap();
    let mut rows: Vec<_> = findings
        .iter()
        .map(|finding| {
            (
                finding["line"].as_u64().unwrap(),
                finding["target"].as_str().unwrap(),
                finding["import"].as_str().unwrap(),
            )
        })
        .collect();
    rows.sort_unstable();
    assert_eq!(
        rows,
        [
            (11, "held-pool-query", "acquire"),
            (27, "held-pool-query", "acquire"),
            (49, "unanalyzable", "service.pool"),
            (50, "unanalyzable", "service.pool"),
            (54, "unanalyzable", "service.pool()"),
            (55, "unanalyzable", "service.pool()"),
            (82, "unanalyzable", "open()"),
            (83, "unanalyzable", "open()"),
            (108, "held-pool-query", "Self::acquires"),
            (109, "held-pool-query", "Worker::acquires"),
            (118, "held-pool-query", "acquire"),
            (134, "held-pool-query", "acquire"),
            (154, "unanalyzable", "open()"),
            (155, "unanalyzable", "open()"),
            (163, "unanalyzable", "pool"),
            (164, "unanalyzable", "pool"),
            (200, "unanalyzable", "self.pool"),
            (201, "unanalyzable", "self.pool"),
            (205, "unanalyzable", "self.pool()"),
            (206, "unanalyzable", "self.pool()"),
            (227, "held-pool-query", "Worker::collision_positive"),
            (261, "held-pool-query", "Self::acquires"),
            (262, "held-pool-query", "LifetimeWorker::acquires"),
            (308, "held-pool-query", "acquire"),
            (325, "unanalyzable", "pool"),
            (326, "unanalyzable", "pool"),
            (346, "unanalyzable", "pool"),
            (347, "unanalyzable", "pool"),
            (370, "unanalyzable", "self.permits"),
            (371, "unanalyzable", "self.permits"),
            (397, "held-pool-query", "acquire"),
        ]
    );
}

#[test]
fn postgres_held_client_factory_built_helper_json_matches_snapshot() {
    let reports = single_case("factory_built_helper");
    let findings = reports["factory_built_helper"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(findings.len(), 2, "{reports}");
    assert!(
        findings
            .iter()
            .all(|f| f["target"] == "held-pool-query" && f["file"] == "src/service.ts"),
        "{reports}"
    );
}

#[test]
fn postgres_held_client_package_backed_json_matches_snapshot() {
    let root = rules_path(RULE, "fixture", "package-backed");
    let reports = assert_saved_fixture_report(
        "postgres_held_client_package_backed",
        &[
            ("default", root.clone(), root.join(".no-mistakes.yml")),
            ("advise", root.clone(), root.join("advise.yml")),
        ],
        &[],
        &[],
    );
    let advised = &reports["advise"]["report"];
    assert_eq!(advised["rules"].as_array().unwrap().len(), 3);
    assert_eq!(advised["advisories"].as_array().unwrap().len(), 2);
}

#[test]
fn postgres_held_client_shared_pool_json_matches_snapshot() {
    let root = rules_path(RULE, "fixture", "shared-pool");
    let reports = assert_saved_fixture_report(
        "postgres_held_client_shared_pool",
        &[
            ("shared", root.clone(), root.join(".no-mistakes.yml")),
            ("different", root.clone(), root.join("different.yml")),
            ("unnamed", root.clone(), root.join("unnamed.yml")),
        ],
        &[],
        &[],
    );
    let rules = &reports["shared"]["report"]["rules"];
    assert_eq!(rules.as_array().unwrap().len(), 5);
    for case in ["different", "unnamed"] {
        assert!(reports[case]["report"]["rules"]
            .as_array()
            .unwrap()
            .is_empty());
    }
}

#[test]
fn postgres_held_client_pool_argument_default_json_matches_snapshot() {
    let root = rules_path(RULE, "fixture", "pool-argument-default");
    let reports = assert_saved_fixture_report(
        "postgres_held_client_pool_argument_default",
        &[("defaults", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let rules = reports["defaults"]["report"]["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 21);
    assert_eq!(
        rules
            .iter()
            .filter(|r| r["target"] == "unanalyzable")
            .count(),
        9
    );
}

#[test]
fn postgres_held_client_forwarded_pool_json_matches_snapshot() {
    let reports = single_case("forwarded_pool");
    let report = &reports["forwarded_pool"]["report"];
    assert_eq!(report["rules"].as_array().unwrap().len(), 6);
    assert_eq!(report["advisories"].as_array().unwrap().len(), 12);
}

#[test]
fn postgres_held_client_unnamed_default_json_matches_snapshot() {
    let root = rules_path(RULE, "fixture", "unnamed-default");
    assert_saved_fixture_report(
        "postgres_held_client_unnamed_default",
        &[
            ("unnamed", root.clone(), root.join(".no-mistakes.yml")),
            ("named", root.clone(), root.join("named.yml")),
        ],
        &[],
        &[],
    );
}
