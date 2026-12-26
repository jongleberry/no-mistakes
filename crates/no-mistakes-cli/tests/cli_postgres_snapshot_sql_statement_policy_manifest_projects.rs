use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};
use super::cli_postgres_snapshot_sql_statement_policy_manifest::{incomplete_message, RULE};

#[test]
fn scenario_manifests_follow_scoped_imports() {
    let root = rules_path(RULE, "fixture", "scenario-manifest");
    let sibling = root.join("project/app");
    let sibling_format = rules_path(RULE, "fixture", "scenario-manifest-format").join("app");
    let sibling_ancestor =
        rules_path(RULE, "fixture", "scenario-manifest-ancestor-format").join("app");
    let sibling_shadow =
        rules_path(RULE, "fixture", "scenario-manifest-ancestor-shadow").join("app");
    let request_ancestor =
        rules_path(RULE, "fixture", "scenario-manifest-request-ancestor").join("app");
    let request_shadow =
        rules_path(RULE, "fixture", "scenario-manifest-request-ancestor").join("cjs-app");
    let reports = assert_saved_fixture_report(
        "postgres_sql_statement_policy_manifest_sibling",
        &[
            ("sibling", sibling.clone(), sibling.join("sibling.yml")),
            (
                "sibling-esm",
                sibling_format.clone(),
                sibling_format.join("sibling-esm.yml"),
            ),
            (
                "sibling-ancestor",
                sibling_ancestor.clone(),
                sibling_ancestor.join("sibling-ancestor.yml"),
            ),
            (
                "sibling-shadow",
                sibling_shadow.clone(),
                sibling_shadow.join("sibling-shadow.yml"),
            ),
            (
                "request-ancestor",
                request_ancestor.clone(),
                request_ancestor.join("nested-ancestor.yml"),
            ),
            (
                "request-shadow",
                request_shadow.clone(),
                request_shadow.join("nested-shadow.yml"),
            ),
        ],
        &[],
        &[],
    );
    for name in [
        "sibling",
        "sibling-esm",
        "sibling-ancestor",
        "sibling-shadow",
        "request-ancestor",
        "request-shadow",
    ] {
        assert_eq!(reports[name]["exitCode"], 0, "{name}: {reports}");
    }
    for (case, args) in [
        ("local", &[][..]),
        ("esm", &[][..]),
        ("commonjs", &[][..]),
        ("forced", &["--tsconfig", "forced.json"][..]),
    ] {
        let reports = assert_saved_fixture_report(
            &format!("postgres_sql_statement_policy_manifest_{case}"),
            &[(case, root.clone(), root.join(format!("{case}-query.yml")))],
            &[],
            args,
        );
        assert_eq!(reports[case]["exitCode"], 0, "{reports}");
    }
}

#[test]
fn scenario_manifests_preserve_redirect_alias_ownership() {
    let root = rules_path(RULE, "fixture", "scenario-manifest");
    let reports = assert_saved_fixture_report(
        "postgres_sql_statement_policy_manifest_redirects",
        &["redirect-only", "redirect-mixed"]
            .map(|case| (case, root.clone(), root.join(format!("{case}.yml")))),
        &[],
        &[],
    );
    assert_eq!(reports["redirect-only"], reports["redirect-mixed"]);
    assert_eq!(
        reports["redirect-only"]["report"]["rules"][0]["file"],
        "invalid.ts"
    );
}

#[test]
fn scenario_manifests_respect_broken_child_config() {
    let root = rules_path(RULE, "fixture", "scenario-manifest");
    let reports = assert_saved_fixture_report(
        "postgres_sql_statement_policy_manifest_broken_child",
        &[("broken", root.clone(), root.join("broken-child.yml"))],
        &[],
        &[],
    );
    let message = incomplete_message(&reports["broken"]);
    assert!(
        message.contains("project/shared/child/ids.mts"),
        "{message}"
    );
    assert!(message.contains("@plans/local"), "{message}");
}

#[test]
fn linked_projects_manifest_check_json_snapshot() {
    let root = rules_path(RULE, "fixture", "scenario-manifest").join("linked");
    let reports = assert_saved_fixture_report(
        "postgres_linked_projects_manifest",
        &[("linked", root.clone(), root.join("case.yml"))],
        &[],
        &[],
    );
    let findings = reports["linked"]["report"]["rules"].as_array().unwrap();
    assert_eq!(findings.len(), 1);
    assert!(findings[0]["message"]
        .as_str()
        .unwrap()
        .contains("plan scenario `shared-id`"));
}
