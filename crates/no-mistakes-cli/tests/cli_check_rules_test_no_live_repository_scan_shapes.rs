use serde_json::Value;

#[test]
fn nested_require_reports_the_inner_load_only() {
    let root = crate::check_json_snapshot::rules_path(
        "test-no-live-repository-scan",
        "nested-requires",
        "",
    );
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--format", "json", "--root"])
        .arg(&root)
        .output()
        .unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(report["rules"].as_array().unwrap().is_empty(), "{report}");
    let advisories = report["advisories"].as_array().unwrap();
    assert_eq!(advisories.len(), 1, "{report}");
    assert_eq!(advisories[0]["file"], "tests/nested.test.ts");
    assert_eq!(advisories[0]["line"], 4);
    crate::check_json_snapshot::assert_saved_fixture(
        "test_no_live_repository_scan_nested_requires",
        &[("nested", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn remaining_enumeration_shapes_do_not_silently_pass() {
    let root =
        crate::check_json_snapshot::rules_path("test-no-live-repository-scan", "fixture", "");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--format", "json", "--root"])
        .arg(&root)
        .output()
        .unwrap();
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let source = std::fs::read_to_string(root.join("tests/remaining-shapes.test.ts")).unwrap();
    let line = |marker: &str| {
        source
            .lines()
            .position(|line| line.ends_with(&format!("// {marker}")))
            .unwrap()
            + 1
    };
    let has = |field: &str, marker: &str| {
        report[field].as_array().unwrap().iter().any(|finding| {
            finding["file"] == "tests/remaining-shapes.test.ts" && finding["line"] == line(marker)
        })
    };
    for marker in [
        "shared-temp",
        "shared-child",
        "escaped-fixture",
        "meta-live",
        "meta-eager",
        "extra-live",
        "extra-named",
    ] {
        assert!(has("rules", marker), "missing {marker}: {report}");
    }
    for marker in ["meta-unresolved", "meta-array-unresolved"] {
        assert!(has("advisories", marker), "missing {marker}: {report}");
    }
    for marker in [
        "nested-fixture",
        "meta-fixture",
        "extra-fixture",
        "local-glob",
    ] {
        assert!(
            !has("rules", marker) && !has("advisories", marker),
            "{marker}: {report}"
        );
    }
}

#[test]
fn issue_6346_owned_roots_check_json_snapshot() {
    let cases = [
        "issue-6346",
        "issue-6346-controls",
        "issue-6346-followup",
        "issue-6346-strict",
        "issue-6346-asset-anchors",
        "issue-6346-fixture-globs",
        "issue-6346-final-review",
        "issue-6346-process-imports",
        "issue-6346-replaced-cwd",
        "issue-6346-vite-parent",
    ]
    .map(|name| {
        let root = crate::check_json_snapshot::rules_path("test-no-live-repository-scan", name, "");
        (name, root.clone(), root.join(".no-mistakes.yml"))
    });
    crate::check_json_snapshot::assert_saved_fixture(
        "test_no_live_repository_scan_issue_6346",
        &cases,
    );
}

#[test]
fn downstream_owned_roots_check_json_snapshot() {
    let root = crate::check_json_snapshot::rules_path(
        "test-no-live-repository-scan",
        "issue-6346-downstream",
        "",
    );
    let result = crate::check_json_snapshot::assert_saved_fixture_report(
        "test_no_live_repository_scan_issue_6346_downstream",
        &[("downstream", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let report = &result["downstream"]["report"];
    let files = |field: &str| {
        report[field]
            .as_array()
            .unwrap()
            .iter()
            .map(|finding| finding["file"].as_str().unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        files("advisories"),
        ["tests/05-mock.test.ts", "tests/09-cleanup.test.ts"]
    );
    assert_eq!(files("rules"), ["tests/live.test.ts"]);
}

#[test]
fn downstream_ownership_guards_check_json_snapshot() {
    let root = crate::check_json_snapshot::rules_path(
        "test-no-live-repository-scan",
        "issue-6346-downstream-guards",
        "",
    );
    let result = crate::check_json_snapshot::assert_saved_fixture_report(
        "test_no_live_repository_scan_issue_6346_downstream_guards",
        &[(
            "downstream_guards",
            root.clone(),
            root.join(".no-mistakes.yml"),
        )],
        &[],
        &[],
    );
    let report = &result["downstream_guards"]["report"];
    let advice = report["advisories"].as_array().unwrap();
    let live = report["rules"].as_array().unwrap();
    assert_eq!(advice.len(), 9, "{report}");
    assert_eq!(live.len(), 7, "{report}");
    assert_eq!(live[0]["file"], "assets-events.test.ts");
    assert_eq!(live[0]["line"], 6);
    assert_eq!(live[1]["file"], "glob-array-origins.test.ts");
    assert_eq!(live[1]["line"], 11);
    assert_eq!(live[2]["file"], "glob-escape.test.ts");
    assert_eq!(live[2]["line"], 21);
}

#[test]
fn array_glob_cwd_after_spread_check_json_snapshot() {
    let root =
        crate::check_json_snapshot::rules_path("test-no-live-repository-scan", "issue-6503", "");
    crate::check_json_snapshot::assert_saved_fixture(
        "test_no_live_repository_scan_issue_6503",
        &[("spread", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn issue_6420_check_json_snapshot() {
    let root =
        crate::check_json_snapshot::rules_path("test-no-live-repository-scan", "issue-6420", "");
    crate::check_json_snapshot::assert_saved_fixture(
        "test_no_live_repository_scan_issue_6420",
        &[("exports", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn issue_7315_match_base_option_shapes_check_json_snapshot() {
    let root =
        crate::check_json_snapshot::rules_path("test-no-live-repository-scan", "issue-7315", "");
    crate::check_json_snapshot::assert_saved_fixture_report(
        "test_no_live_repository_scan_issue_7315",
        &[("scan", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
}

#[test]
fn issue_7228_match_base_and_inexact_prefixes_check_json_snapshot() {
    let root =
        crate::check_json_snapshot::rules_path("test-no-live-repository-scan", "issue-7228", "");
    let result = crate::check_json_snapshot::assert_saved_fixture_report(
        "test_no_live_repository_scan_issue_7228",
        &[("scan", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let report = &result["scan"]["report"];
    let lines = report["rules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| finding["line"].as_u64().unwrap())
        .collect::<Vec<_>>();
    assert_eq!(lines, [16, 17, 18, 22, 30, 35], "{report}");
    assert!(
        report["advisories"].as_array().unwrap().is_empty(),
        "{report}"
    );
}

#[test]
fn runtime_asset_alternatives_check_json_snapshot() {
    let root =
        crate::check_json_snapshot::rules_path("test-no-live-repository-scan", "issue-6367", "");
    crate::check_json_snapshot::assert_saved_fixture(
        "test_no_live_repository_scan_issue_6367",
        &[("alternatives", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn fixture_boundaries_and_promise_exports() {
    let root =
        crate::check_json_snapshot::rules_path("test-no-live-repository-scan", "boundaries", "");
    crate::check_json_snapshot::assert_saved_fixture(
        "test_no_live_repository_scan_boundaries",
        &[("boundaries", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn glob_temp_links_and_callback_options() {
    let root =
        crate::check_json_snapshot::rules_path("test-no-live-repository-scan", "issue-6390", "");
    crate::check_json_snapshot::assert_saved_fixture(
        "test_no_live_repository_scan_issue_6390",
        &[("scan", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn glob_owned_literal_child() {
    let root =
        crate::check_json_snapshot::rules_path("test-no-live-repository-scan", "issue-6351", "");
    crate::check_json_snapshot::assert_saved_fixture(
        "test_no_live_repository_scan_issue_6351",
        &[("scan", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn static_import_scan_consumers() {
    let root =
        crate::check_json_snapshot::rules_path("test-no-live-repository-scan", "issue-6366", "");
    crate::check_json_snapshot::assert_saved_fixture(
        "test_no_live_repository_scan_issue_6366",
        &[("scan", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn glob_module_pattern_and_literal_cwd() {
    let root =
        crate::check_json_snapshot::rules_path("test-no-live-repository-scan", "issue-6559", "");
    let checkout = crate::check_json_snapshot::rules_path(
        "test-no-live-repository-scan",
        "issue-6559-parent",
        "[x]/project",
    );
    crate::check_json_snapshot::assert_saved_fixture(
        "test_no_live_repository_scan_issue_6559",
        &[
            ("scan", root.clone(), root.join(".no-mistakes.yml")),
            (
                "checkout",
                checkout.clone(),
                checkout.join(".no-mistakes.yml"),
            ),
        ],
    );
}
