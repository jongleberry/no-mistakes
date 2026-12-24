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

fn batch_results(root: &std::path::Path, reports: &[Value]) -> Vec<Value> {
    let output = analyze_project_json_impl(crate::options::test_json_arg(
        json!({ "root": root, "reports": reports }).to_string(),
    ))
    .unwrap();
    let value: Value = serde_json::from_str(&output).unwrap();
    value["reports"]
        .as_array()
        .unwrap()
        .iter()
        .map(|report| report["result"].clone())
        .collect()
}

#[test]
fn mixed_batch_keeps_each_catalogs_ambient_module_classes() {
    // The root config includes `types/runtime.d.ts` and `feature/tsconfig.json`
    // does not. Both resolve imports identically, so only ownership decides
    // whether `fixture:runtime` proves the feature class extends Error.
    let root = no_mistakes_invocation::RepoPath::resolve_os_path(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")),
        "../../fixtures/tsconfig/nested-discovery/ambient-ownership",
    );
    let reports = [
        json!({"type": "check"}),
        json!({"type": "dependencies", "files": ["feature/errors.ts"], "relationships": ["call"]}),
        json!({"type": "dependencies", "files": ["feature/errors.ts"], "relationships": ["all"]}),
        json!({"type": "dependents", "files": ["types/runtime.d.ts"], "relationships": ["all"]}),
        json!({"type": "flow", "target": "feature/errors.ts", "direction": "deps", "depth": 2, "relationships": ["call"]}),
    ];
    let mixed = batch_results(&root, &reports);
    for (report, batched) in reports.iter().zip(&mixed) {
        let standalone = batch_results(&root, std::slice::from_ref(report));
        assert_eq!(batched, &standalone[0], "{report}");
    }
    assert_eq!(mixed[0]["rules"][0]["file"], "feature/errors.ts", "{}", mixed[0]);
}

#[test]
fn covering_scope_split_does_not_add_a_second_fact_parse() {
    let fixture = no_mistakes::test_support::materialize_saved_fixture(&nested_discovery_fixture());
    let root = fixture.path().canonicalize().unwrap();
    let run = |reports: Value| {
        no_mistakes::ast::begin_parse_count(&root);
        analyze_project_json_impl(crate::options::test_json_arg(
            json!({ "root": root, "reports": reports }).to_string(),
        ))
        .unwrap();
        no_mistakes::ast::finish_parse_count(&root)
    };
    let legacy_reports = json!([
        { "type": "resolveCheck", "files": ["it/a.test.mts"] },
        {
            "type": "flow",
            "target": "it/a.test.mts",
            "direction": "deps",
            "depth": 1,
            "relationships": ["import"]
        },
        { "type": "check" }
    ]);
    let mut mixed_reports = legacy_reports.as_array().unwrap().clone();
    mixed_reports.insert(
        0,
        json!({
            "type": "dependencies",
            "files": ["it/a.test.mts"],
            "relationships": ["import"]
        }),
    );

    let legacy = run(legacy_reports);
    let mixed = run(Value::Array(mixed_reports));

    assert!(!legacy.is_empty(), "fixture files must be parsed");
    assert_eq!(
        mixed, legacy,
        "the covering dependencies scope must join the same batched fact pass"
    );
}
