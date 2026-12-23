use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn postgres_rust_sqlx_unbounded_identifiers_check_json_snapshot() {
    let root = rules_path(
        "postgres-no-unbounded-sql-identifier",
        "fixture",
        "rust-sqlx",
    );
    let counter = root.parent().unwrap().join("rust-sqlx-counter");
    let exclude = root.parent().unwrap().join("rust-sqlx-exclude");
    let projects = root.parent().unwrap().join("rust-sqlx-projects");
    let chained = root.parent().unwrap().join("rust-sqlx-chained");
    let typed = root.parent().unwrap().join("rust-sqlx-typed");
    let report = assert_saved_fixture_report(
        "postgres_rust_sqlx_unbounded_identifiers",
        &[
            ("identifiers", root.clone(), root.join(".no-mistakes.yml")),
            ("counter", counter.clone(), counter.join(".no-mistakes.yml")),
            ("exclude", exclude.clone(), exclude.join(".no-mistakes.yml")),
            (
                "projects",
                projects.clone(),
                projects.join(".no-mistakes.yml"),
            ),
            ("chained", chained.clone(), chained.join(".no-mistakes.yml")),
            ("typed", typed.clone(), typed.join(".no-mistakes.yml")),
        ],
        &[],
        &[],
    );
    let exclude_report = &report["exclude"]["report"];
    let exclude_findings = exclude_report["rules"].as_array().unwrap();
    assert_eq!(exclude_findings.len(), 1, "{exclude_report}");
    assert_eq!(exclude_findings[0]["file"], "src/reported.rs");
    let projects_report = &report["projects"]["report"];
    let projects_findings = projects_report["rules"].as_array().unwrap();
    assert_eq!(projects_findings.len(), 1, "{projects_report}");
    assert_eq!(projects_findings[0]["file"], "app/queries.rs");
    let counter_report = &report["counter"];
    assert_eq!(counter_report["exitCode"], 0);
    assert!(counter_report["report"]["rules"]
        .as_array()
        .unwrap()
        .is_empty());
    let chained_findings = report["chained"]["report"]["rules"].as_array().unwrap();
    assert_eq!(chained_findings.len(), 5, "{chained_findings:?}");
    assert!(chained_findings
        .iter()
        .all(|finding| finding["file"] == "src/reported.rs"));
    let typed_findings = report["typed"]["report"]["rules"].as_array().unwrap();
    assert_eq!(typed_findings.len(), 7, "{typed_findings:?}");
    assert!(typed_findings
        .iter()
        .all(|finding| finding["file"] == "src/reported.rs"));
    let report = &report["identifiers"]["report"];
    assert!(report["incomplete"]
        .as_array()
        .unwrap()
        .iter()
        .any(|entry| {
            entry["consumer"] == "postgres-no-unbounded-sql-identifier"
                && entry["file"] == "src/invalid.rs"
        }));
}
