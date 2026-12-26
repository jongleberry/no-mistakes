#[test]
fn analyze_project_dispatches_flow_report() {
    let output = analyze_project_json_impl(crate::options::test_json_arg(
        json!({
            "root": fixture_root("tests-impact-symbol"),
            "reports": [{
                "type": "flow",
                "id": "flow",
                "target": "utils.mts#parseDate",
                "direction": "both",
                "depth": 1,
                "relationships": ["import"]
            }]
        })
        .to_string(),
    ))
    .unwrap();
    let value: Value = serde_json::from_str(&output).unwrap();

    assert_eq!(value["reports"][0]["id"], "flow");
    assert_eq!(
        value["reports"][0]["result"]["target"],
        "utils.mts#parseDate"
    );
    assert!(!value["reports"][0]["result"]["nodes"]
        .as_array()
        .unwrap()
        .is_empty());
}

#[test]
fn flow_napi_rejects_unknown_direction() {
    let error = crate::flow_json_impl(crate::options::test_json_arg(
        json!({
            "root": fixture_root("tests-impact-symbol"),
            "target": "utils.mts#parseDate",
            "direction": "sideways"
        })
        .to_string(),
    ))
    .unwrap_err();

    assert!(error.reason.contains("unknown flow direction: sideways"));
}

#[test]
fn flow_napi_direct_impl_returns_report_and_validates_options() {
    let output = crate::flow_json_impl(crate::options::test_json_arg(
        json!({
            "root": fixture_root("tests-impact-symbol"),
            "target": "utils.mts#parseDate",
            "direction": "deps",
            "depth": 1,
            "relationships": ["import"]
        })
        .to_string(),
    ))
    .unwrap();
    let value: Value = serde_json::from_str(&output).unwrap();
    assert_eq!(value["target"], "utils.mts#parseDate");

    let missing_target = crate::flow_json_impl(crate::options::test_json_arg(
        json!({
            "root": fixture_root("tests-impact-symbol")
        })
        .to_string(),
    ))
    .unwrap_err();
    assert!(missing_target
        .reason
        .contains("target is required for flow"));

    let bad_relationship = crate::flow_json_impl(crate::options::test_json_arg(
        json!({
            "root": fixture_root("tests-impact-symbol"),
            "target": "utils.mts#parseDate",
            "relationships": ["missing"]
        })
        .to_string(),
    ))
    .unwrap_err();
    assert!(bad_relationship.reason.contains("unknown relationship"));
}

#[test]
fn flow_napi_direct_impl_includes_vitest_setup_relationships() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/test-plan/vitest-setup-dependencies",
    );
    let output = crate::flow_json_impl(crate::options::test_json_arg(
        json!({
            "root": root,
            "target": "setup/conditional-a.ts",
            "direction": "dependents",
            "depth": 1,
            "relationships": ["test"]
        })
        .to_string(),
    ))
    .unwrap();
    let value: Value = serde_json::from_str(&output).unwrap();
    assert!(
        value["edges"].as_array().unwrap().iter().any(|edge| {
            edge["from"] == "conditional-owner/conditional.test.ts"
                && edge["to"] == "setup/conditional-a.ts"
                && edge["kind"] == "vitest-setup"
        }),
        "{value:#}"
    );
}

#[test]
fn flow_napi_import_only_target_keeps_vitest_config_imports() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/test-plan/vitest-setup-dependencies",
    );
    let output = crate::flow_json_impl(crate::options::test_json_arg(
        json!({
            "root": root,
            "target": "vitest.config.ts",
            "direction": "deps",
            "depth": 1,
            "relationships": ["import"]
        })
        .to_string(),
    ))
    .unwrap();
    let value: Value = serde_json::from_str(&output).unwrap();
    assert!(
        value["edges"].as_array().unwrap().iter().any(|edge| {
            edge["from"] == "vitest.config.ts"
                && edge["to"] == "config/setup-selector.ts"
                && edge["kind"] == "import"
        }),
        "{value:#}"
    );
}

#[test]
fn flow_and_dependents_napi_include_private_rust_items() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../test-cases/codebase-analysis/rust-private-item-symbols/fixture",
    );
    for (target, expected) in [
        (
            "src/lib.rs#helper",
            vec!["src/child.rs", "src/child_glob.rs"],
        ),
        ("src/lib.rs#quiet", vec![]),
        ("src/cove.rs#secret", vec![]),
    ] {
        let deps: Value = serde_json::from_str(
            &crate::dependents_json_impl(crate::options::test_json_arg(
                json!({
                    "root": root,
                    "files": [target],
                    "depth": 1,
                    "relationships": ["rust"]
                })
                .to_string(),
            ))
            .unwrap(),
        )
        .unwrap();
        let files: Vec<&str> = deps["files"]
            .as_array()
            .unwrap()
            .iter()
            .map(|entry| entry["path"].as_str().unwrap())
            .collect();
        assert_eq!(files, expected, "dependents {target}: {deps:#}");

        let flow: Value = serde_json::from_str(
            &crate::flow_json_impl(crate::options::test_json_arg(
                json!({
                    "root": root,
                    "target": target,
                    "direction": "dependents",
                    "depth": 1,
                    "relationships": ["rust"]
                })
                .to_string(),
            ))
            .unwrap(),
        )
        .unwrap();
        let edges: Vec<&str> = flow["edges"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|edge| edge["to"] == target && edge["kind"] == "rust-use")
            .map(|edge| edge["from"].as_str().unwrap())
            .collect();
        assert_eq!(edges, expected, "flow {target}: {flow:#}");
    }
}
