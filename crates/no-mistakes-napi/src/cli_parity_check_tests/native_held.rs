use super::*;

#[test]
fn native_held_client_check_matches_analyze_project() {
    let mut base = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for part in [
        "..",
        "..",
        "test-cases",
        "rules",
        "postgres-held-client-imported-calls",
        "fixture",
    ] {
        base.push(part);
    }
    for case in [
        "native-go",
        "native-csharp",
        "native-swift",
        "native-python",
    ] {
        let root = base.join(case);
        let check: Value = serde_json::from_str(
            &check_json_impl(test_json_arg(json!({"root": root}).to_string())).unwrap(),
        )
        .unwrap();
        let project: Value = serde_json::from_str(
            &crate::analyze_project::analyze_project_json_impl(test_json_arg(
                json!({"root": root, "reports": [{"type": "check"}]}).to_string(),
            ))
            .unwrap(),
        )
        .unwrap();
        assert_eq!(project["reports"][0]["result"], check, "{case}");
        let rules = check["rules"].as_array().unwrap();
        assert!(rules.len() >= 10, "{case}: {check}");
        assert!(
            rules.iter().any(|f| f["target"] == "held-pool-query"),
            "{case}"
        );
        assert!(
            rules.iter().any(|f| f["target"] == "external-call"),
            "{case}"
        );
        assert!(
            rules.iter().any(|f| f["target"] == "unanalyzable"),
            "{case}"
        );
    }
}

#[test]
fn transaction_factories_check_matches_analyze_project() {
    let mut root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for part in [
        "..",
        "..",
        "test-cases",
        "rules",
        "postgres-held-client-imported-calls",
        "fixture",
        "transaction-factories",
    ] {
        root.push(part);
    }
    let check: Value = serde_json::from_str(
        &check_json_impl(test_json_arg(json!({"root": root}).to_string())).unwrap(),
    )
    .unwrap();
    let project: Value = serde_json::from_str(
        &crate::analyze_project::analyze_project_json_impl(test_json_arg(
            json!({"root": root, "reports": [{"type": "check"}]}).to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(project["reports"][0]["result"], check);
    let rules = check["rules"].as_array().unwrap();
    assert!(rules.iter().any(|f| f["target"] == "external-call"));
    assert!(rules.iter().any(|f| f["target"] == "held-pool-query"));
    let mut without_option = root.clone();
    without_option.push("without-option.yml");
    let quiet: Value = serde_json::from_str(
        &check_json_impl(test_json_arg(
            json!({"root": root, "config": without_option}).to_string(),
        ))
        .unwrap(),
    )
    .unwrap();
    assert_eq!(quiet["rules"], json!([]));
}
