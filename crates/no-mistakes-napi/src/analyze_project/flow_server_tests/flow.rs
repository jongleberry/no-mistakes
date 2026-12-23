#[test]
fn analyze_project_dispatches_flow_report() {
    let output = analyze_project_json_impl(
        crate::options::test_json_arg(json!({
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
        .to_string(),)
    )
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
    let error = crate::flow_json_impl(
        crate::options::test_json_arg(json!({
            "root": fixture_root("tests-impact-symbol"),
            "target": "utils.mts#parseDate",
            "direction": "sideways"
        })
        .to_string(),)
    )
    .unwrap_err();

    assert!(error.reason.contains("unknown flow direction: sideways"));
}

#[test]
fn flow_napi_direct_impl_returns_report_and_validates_options() {
    let output = crate::flow_json_impl(
        crate::options::test_json_arg(json!({
            "root": fixture_root("tests-impact-symbol"),
            "target": "utils.mts#parseDate",
            "direction": "deps",
            "depth": 1,
            "relationships": ["import"]
        })
        .to_string(),)
    )
    .unwrap();
    let value: Value = serde_json::from_str(&output).unwrap();
    assert_eq!(value["target"], "utils.mts#parseDate");

    let missing_target = crate::flow_json_impl(
        crate::options::test_json_arg(json!({
            "root": fixture_root("tests-impact-symbol")
        })
        .to_string(),)
    )
    .unwrap_err();
    assert!(missing_target
        .reason
        .contains("target is required for flow"));

    let bad_relationship = crate::flow_json_impl(
        crate::options::test_json_arg(json!({
            "root": fixture_root("tests-impact-symbol"),
            "target": "utils.mts#parseDate",
            "relationships": ["missing"]
        })
        .to_string(),)
    )
    .unwrap_err();
    assert!(bad_relationship.reason.contains("unknown relationship"));
}

#[test]
fn flow_napi_direct_impl_includes_vitest_setup_relationships() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/test-plan/vitest-setup-dependencies",
    );
    let output = crate::flow_json_impl(
        crate::options::test_json_arg(json!({
            "root": root,
            "target": "setup/conditional-a.ts",
            "direction": "dependents",
            "depth": 1,
            "relationships": ["test"]
        })
        .to_string(),)
    )
    .unwrap();
    let value: Value = serde_json::from_str(&output).unwrap();
    assert!(value["edges"].as_array().unwrap().iter().any(|edge| {
        edge["from"] == "conditional-owner/conditional.test.ts"
            && edge["to"] == "setup/conditional-a.ts"
            && edge["kind"] == "vitest-setup"
    }), "{value:#}");
}

#[test]
fn flow_napi_import_only_target_keeps_vitest_config_imports() {
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/test-plan/vitest-setup-dependencies",
    );
    let output = crate::flow_json_impl(
        crate::options::test_json_arg(json!({
            "root": root,
            "target": "vitest.config.ts",
            "direction": "deps",
            "depth": 1,
            "relationships": ["import"]
        })
        .to_string(),)
    )
    .unwrap();
    let value: Value = serde_json::from_str(&output).unwrap();
    assert!(value["edges"].as_array().unwrap().iter().any(|edge| {
        edge["from"] == "vitest.config.ts"
            && edge["to"] == "config/setup-selector.ts"
            && edge["kind"] == "import"
    }), "{value:#}");
}

fn nested_discovery_fixture() -> PathBuf {
    no_mistakes_invocation::RepoPath::resolve_os_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/tsconfig/nested-discovery/issue",
    )
}

#[test]
fn analyze_project_splits_covering_dependencies_from_legacy_flow_resolution() {
    let output = analyze_project_json_impl(crate::options::test_json_arg(
        json!({
            "root": nested_discovery_fixture(),
            "reports": [
                {
                    "type": "dependencies",
                    "id": "deps",
                    "files": ["it/a.test.mts"],
                    "relationships": ["import"]
                },
                {
                    "type": "flow",
                    "id": "flow",
                    "target": "it/a.test.mts",
                    "direction": "deps",
                    "depth": 1,
                    "relationships": ["import"]
                }
            ]
        })
        .to_string(),
    ))
    .unwrap();
    let value: Value = serde_json::from_str(&output).unwrap();
    let dependencies = &value["reports"][0]["result"];
    let flow = &value["reports"][1]["result"];

    assert!(
        dependencies["files"]
            .as_array()
            .unwrap()
            .iter()
            .any(|file| file["path"] == "web/lib/a.ts"),
        "{dependencies}"
    );
    assert_eq!(
        dependencies["tsconfig_provenance"][0]["config"], "it/tsconfig.json",
        "{dependencies}"
    );
    let nodes = flow["nodes"].as_array().unwrap();
    assert!(
        nodes.iter().any(|node| node["module"] == "@/lib/a"),
        "{flow}"
    );
    assert!(
        !nodes.iter().any(|node| node["file"] == "web/lib/a.ts"),
        "{flow}"
    );
}
