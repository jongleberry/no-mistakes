#[test]
fn duplicate_test_bodies_share_prepared_parses_with_dependency_queries() {
    let saved = no_mistakes::test_support::rule_fixture_root("test-no-duplicate-bodies");
    let materialized = no_mistakes::test_support::materialize_saved_fixture(&saved);
    let root = materialized.path();
    // The directive audit scans comments separately from the analysis fact pass.
    let config = no_mistakes_invocation::RepoPath::resolve_os_path(root, "no-audit.yml");
    no_mistakes::ast::begin_parse_count(root);
    let direct =
        crate::options::test_json_arg(serde_json::json!({ "root": root, "config": config }));
    let direct: serde_json::Value =
        serde_json::from_str(&crate::check_json_impl(direct).unwrap()).unwrap();

    let direct_counts = no_mistakes::ast::finish_parse_count(root);
    no_mistakes::ast::begin_parse_count(root);
    let options = crate::options::test_json_arg(serde_json::json!({
        "root": root,
        "config": config,
        "reports": [
            { "type": "dependencies", "files": ["first.test.ts"], "relationships": ["import"] },
            { "type": "check" }
        ]
    }));
    let aggregate: serde_json::Value =
        serde_json::from_str(&crate::analyze_project_json_impl(options).unwrap()).unwrap();
    let counts = no_mistakes::ast::finish_parse_count(root);
    let findings = &aggregate["reports"][1]["result"]["rules"];
    assert_eq!(findings, &direct["rules"]);
    assert_eq!(findings.as_array().unwrap().len(), 3, "{aggregate}");
    for file in ["first.test.ts", "second.test.ts"] {
        let path = no_mistakes_invocation::RepoPath::resolve_os_path(root, file);
        assert_eq!(direct_counts.get(&path), Some(&1), "{direct_counts:?}");
        assert_eq!(counts.get(&path), Some(&1), "{counts:?}");
    }
}
