use super::*;

#[test]
fn scoped_postgres_check_reports_omitted_relations_in_both_node_entry_points() {
    let root = PathBuf::from(fixture_root("postgres-idempotent-guards"));
    let mut options = json!({"root": root, "config": root.join("review-omitted-bounds.yml")});
    let check: serde_json::Value = serde_json::from_str(
        &check_json_impl(crate::options::test_json_arg(options.to_string())).unwrap(),
    )
    .unwrap();
    options["reports"] = json!([{"type": "check"}]);
    let project: serde_json::Value = serde_json::from_str(
        &crate::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
            options.to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(project["reports"][0]["result"], check);
    assert_eq!(check["rules"][0]["target"], "table:readers");
    let warning = check["warnings"][0].as_str().unwrap();
    assert!(
        warning.contains("public.entries (review-omitted-bounds.sql:9)"),
        "{check}"
    );
}

#[test]
fn native_postgres_utility_compatibility_matches_analyze_project() {
    let root = PathBuf::from(fixture("rules", "postgres-require-named-constraints"))
        .join("supported-forms");
    let config = root.join(".no-mistakes.yml");
    let options = json!({"root": root, "config": config});
    let check: serde_json::Value = serde_json::from_str(
        &check_json_impl(crate::options::test_json_arg(options.to_string())).unwrap(),
    )
    .unwrap();
    let project: serde_json::Value = serde_json::from_str(
        &crate::analyze_project::analyze_project_json_impl(crate::options::test_json_arg(
            json!({
                "root": root, "config": config, "reports": [{"type": "check"}]
            })
            .to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(project["reports"][0]["result"], check);
    assert_eq!(check["rules"], json!([]));
    let advisories = check["advisories"].as_array().unwrap();
    assert_eq!(advisories.len(), 2, "{check}");
    for prefix in ["CREATE EXTENSION", "CREATE USER"] {
        assert!(
            advisories
                .iter()
                .any(|finding| finding["target"].as_str().unwrap().starts_with(prefix)),
            "{check}"
        );
    }
}
