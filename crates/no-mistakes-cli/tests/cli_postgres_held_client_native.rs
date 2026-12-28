use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

const RULE: &str = no_mistakes::codebase::rules::postgres_held_client::RULE_ID;

#[test]
fn postgres_held_client_go_assigned_requests_json_matches_snapshot() {
    let root = rules_path(RULE, "fixture", "go-assigned-requests");
    let cases = [
        ("listed", root.clone(), root.join(".no-mistakes.yml")),
        ("unlisted", root.clone(), root.join("unlisted.yml")),
        ("allowed", root.clone(), root.join("allowed.yml")),
    ];
    let reports = assert_saved_fixture_report(
        "postgres_held_client_go_assigned_requests",
        &cases,
        &[],
        &[],
    );
    let rules = |label: &str| reports[label]["report"]["rules"].as_array().unwrap();
    // The comments in the fixture mark each reported line, and each one that cannot be judged.
    for finding in rules("listed") {
        let line = finding["sourceLine"].as_str().unwrap();
        let unproven = line.contains("// unproven") && finding["target"] == "unanalyzable";
        assert!(line.contains("// reported") || unproven, "{finding}");
    }
    assert_eq!(rules("listed").len(), 89);
    for label in ["unlisted", "allowed"] {
        // Deferred pool queries on escaped checkouts and acquisitions from unnamed pools are
        // reported even without net/http.
        let [field_q, literal_q, closure_q, helper, computed] = &rules(label)[..] else {
            panic!("{label}: {:?}", rules(label));
        };
        for query in [field_q, literal_q, closure_q] {
            assert_eq!(query["file"], "captures_and_switches.go", "{label}");
            assert_eq!(query["import"], "pool.Exec", "{label}");
        }
        assert_eq!(helper["file"], "mixed_helper.go", "{label}");
        assert_eq!(helper["target"], "unanalyzable", "{label}");
        assert_eq!(computed["import"], "<dynamic>.Begin", "{label}");
        assert_eq!(computed["target"], "unanalyzable", "{label}");
    }
}

#[test]
fn postgres_held_client_native_pools_json_matches_snapshot() {
    let cases = [
        ("native_go", "native-go", ".no-mistakes.yml"),
        ("native_go_allowed", "native-go", "allow.yml"),
        ("native_csharp", "native-csharp", ".no-mistakes.yml"),
        ("native_swift", "native-swift", ".no-mistakes.yml"),
        (
            "native_swift_included",
            "native-swift",
            "errors-partway.yml",
        ),
        ("native_python", "native-python", ".no-mistakes.yml"),
        (
            "outer_handler_same_type",
            "outer-handler-same-type",
            ".no-mistakes.yml",
        ),
        (
            "native_driver_proof",
            "native-driver-proof",
            ".no-mistakes.yml",
        ),
        (
            "native_driver_proof_excluded",
            "native-driver-proof",
            "exclude.yml",
        ),
        ("native_go_scopes", "native-go-scopes", ".no-mistakes.yml"),
    ]
    .map(|(label, dir, cfg)| {
        let root = rules_path(RULE, "fixture", dir);
        (label, root.clone(), root.join(cfg))
    });
    let reports =
        assert_saved_fixture_report("postgres_held_client_native_pools", &cases, &[], &[]);

    for (label, root, config_path) in &cases {
        let cli_rules = reports[label]["report"]["rules"].as_array().unwrap();
        assert!(!cli_rules.is_empty(), "{label} should report findings");
        // Verify Rust library / N-API check_runner parity with CLI output.
        let api_report = no_mistakes::check_runner::run_all_with_options(
            root.clone(),
            Some(config_path.clone()),
            None,
            false,
            false,
            no_mistakes::check_runner::AnalysisOptions::default(),
        )
        .unwrap();
        let mut api_rules: Vec<_> = api_report
            .rules
            .iter()
            .map(|f| (f.file.as_str(), f.line, f.target.as_deref()))
            .collect();
        let mut expected: Vec<_> = cli_rules
            .iter()
            .map(|f| {
                (
                    f["file"].as_str().unwrap(),
                    f["line"].as_u64().unwrap() as usize,
                    f["target"].as_str(),
                )
            })
            .collect();
        api_rules.sort();
        expected.sort();
        assert_eq!(api_rules, expected, "{label} API/CLI parity");
    }
}

/// An `allowModules` entry that hides a Python or Rust call is used. An unread file
/// leaves that open, so no entry is called stale.
#[test]
fn postgres_held_client_native_allow_usage_json_matches_snapshot() {
    let cases = [
        ("python", "native-allow-usage/python"),
        ("rust", "native-allow-usage/rust"),
        ("unread", "native-allow-usage/unread"),
    ]
    .map(|(label, dir)| {
        let root = rules_path(RULE, "fixture", dir);
        (label, root.clone(), root.join(".no-mistakes.yml"))
    });
    assert_saved_fixture_report("postgres_held_client_native_allow_usage", &cases, &[], &[]);
}

#[test]
fn postgres_held_client_go_goroutine_receiver_json_matches_snapshot() {
    let root = rules_path(RULE, "fixture", "go-goroutine-receiver");
    let cases = [("listed", root.clone(), root.join(".no-mistakes.yml"))];
    let reports = assert_saved_fixture_report(
        "postgres_held_client_go_goroutine_receiver",
        &cases,
        &[],
        &[],
    );
    let findings = reports["listed"]["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 3, "{findings:?}");
    let summary: Vec<_> = findings
        .iter()
        .map(|f| (f["line"].as_u64().unwrap(), f["target"].as_str().unwrap()))
        .collect();
    assert_eq!(
        summary,
        vec![
            (33, "external-call"),
            (43, "external-call"),
            (74, "unanalyzable"),
        ]
    );
}

#[test]
fn postgres_held_client_go_tx_conn_preserves_database_sql_checkout() {
    let root = rules_path(RULE, "fixture", "go-tx-conn");
    let reports = assert_saved_fixture_report(
        "postgres_held_client_go_tx_conn",
        &[("go", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let findings = reports["go"]["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0]["import"], "http.Get");
}

#[test]
fn postgres_held_client_go_begin_receiver() {
    let root = rules_path(RULE, "fixture", "go-begin-receiver");
    let reports = assert_saved_fixture_report(
        "postgres_held_client_go_begin_receiver",
        &[("go", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let findings = reports["go"]["report"]["rules"].as_array().unwrap();
    let mut summary: Vec<_> = findings
        .iter()
        .map(|f| (f["line"].as_u64().unwrap(), f["target"].as_str().unwrap()))
        .collect();
    summary.sort_unstable();
    assert_eq!(
        summary,
        vec![
            (25, "external-call"),
            (39, "external-call"),
            (59, "external-call"),
            (63, "unanalyzable"),
            (64, "unanalyzable"),
        ]
    );
}
