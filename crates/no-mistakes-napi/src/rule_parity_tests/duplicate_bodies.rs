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

#[test]
fn runner_config_helpers_share_tokens_with_duplicate_test_bodies() {
    use no_mistakes_invocation::RepoPath;

    let fixture = no_mistakes::test_support::rule_fixture_root("test-no-duplicate-bodies");
    let saved = RepoPath::resolve_os_path(fixture.parent().unwrap(), "runner");
    let materialized = no_mistakes::test_support::materialize_saved_fixture(&saved);
    let root = materialized.path();
    let helper = RepoPath::resolve_os_path(root, "tests/suite-options.ts");
    for aggregate in [false, true] {
        let report = |config: &str| {
            no_mistakes::ast::begin_parse_count(root);
            let config = RepoPath::resolve_os_path(root, config);
            let value = if aggregate {
                crate::analyze_project_json_impl(crate::options::test_json_arg(serde_json::json!({
                    "root": root, "config": config,
                    "reports": [{ "type": "check" }]
                })))
            } else {
                crate::check_json_impl(crate::options::test_json_arg(serde_json::json!({
                    "root": root, "config": config
                })))
            }
            .unwrap();
            let counts = no_mistakes::ast::finish_parse_count(root);
            let output: serde_json::Value = serde_json::from_str(&value).unwrap();
            let report = if aggregate {
                output["reports"][0]["result"].clone()
            } else {
                output
            };
            (report, counts)
        };
        let (active, active_counts) = report(".no-mistakes.yml");
        let (baseline, baseline_counts) = report("without-duplicate-rule.yml");
        assert!(active["incomplete"].is_null(), "{active}");
        assert_eq!(active["rules"].as_array().unwrap().len(), 4, "{active}");
        assert!(
            baseline["rules"].as_array().unwrap().is_empty(),
            "{baseline}"
        );
        assert_eq!(
            active_counts.get(&helper),
            Some(&1),
            "aggregate={aggregate}: {active_counts:?}"
        );
        assert_eq!(
            baseline_counts.get(&helper),
            Some(&1),
            "aggregate={aggregate}: {baseline_counts:?}"
        );
    }
}

#[test]
fn duplicate_test_bodies_compare_configured_sibling_projects() {
    use no_mistakes_invocation::RepoPath;

    let fixture = no_mistakes::test_support::rule_fixture_root("test-no-duplicate-bodies");
    let saved = RepoPath::resolve_os_path(fixture.parent().unwrap(), "review/sibling");
    let materialized = no_mistakes::test_support::materialize_saved_fixture(&saved);
    let root = RepoPath::resolve_os_path(materialized.path(), "request");
    let direct = crate::check_json_impl(crate::options::test_json_arg(serde_json::json!({
        "root": root
    })))
    .unwrap();
    let aggregate =
        crate::analyze_project_json_impl(crate::options::test_json_arg(serde_json::json!({
            "root": root, "reports": [{ "type": "check" }]
        })))
        .unwrap();
    let direct: serde_json::Value = serde_json::from_str(&direct).unwrap();
    let aggregate: serde_json::Value = serde_json::from_str(&aggregate).unwrap();
    let report = &aggregate["reports"][0]["result"];
    assert_eq!(report["rules"], direct["rules"]);
    for report in [&direct, report] {
        assert!(report["incomplete"].is_null(), "{report}");
        let findings = report["rules"].as_array().unwrap();
        assert_eq!(findings.len(), 1, "{report}");
        let message = findings[0]["message"].as_str().unwrap();
        assert!(
            message.contains("first external case") && message.contains("second external case")
        );
    }
}

#[test]
fn duplicate_test_bodies_audit_jsx_comments_without_reparsing() {
    use no_mistakes_invocation::RepoPath;

    let fixture = no_mistakes::test_support::rule_fixture_root("test-no-duplicate-bodies");
    let saved = RepoPath::resolve_os_path(fixture.parent().unwrap(), "review/comments");
    let materialized = no_mistakes::test_support::materialize_saved_fixture(&saved);
    let root = materialized.path();
    let jsx = RepoPath::resolve_os_path(root, "component.test.tsx");

    no_mistakes::ast::begin_parse_count(root);
    let direct = crate::check_json_impl(crate::options::test_json_arg(serde_json::json!({
        "root": root, "includeSuppressed": true
    })))
    .unwrap();
    let direct_counts = no_mistakes::ast::finish_parse_count(root);

    no_mistakes::ast::begin_parse_count(root);
    let aggregate =
        crate::analyze_project_json_impl(crate::options::test_json_arg(serde_json::json!({
            "root": root,
            "reports": [
                { "type": "dependencies", "files": ["component.test.tsx"], "relationships": ["import"] },
                { "type": "check", "includeSuppressed": true }
            ]
        })))
        .unwrap();
    let aggregate_counts = no_mistakes::ast::finish_parse_count(root);

    let direct: serde_json::Value = serde_json::from_str(&direct).unwrap();
    let aggregate: serde_json::Value = serde_json::from_str(&aggregate).unwrap();
    let report = &aggregate["reports"][1]["result"];
    for report in [&direct, report] {
        assert_eq!(report["rules"].as_array().unwrap().len(), 2, "{report}");
        let suppressed = report["suppressed"].as_array().unwrap();
        assert!(
            suppressed
                .iter()
                .any(|entry| entry["file"] == "component.test.tsx" && entry["line"] == 5),
            "{report}"
        );
    }
    for counts in [direct_counts, aggregate_counts] {
        assert_eq!(counts.get(&jsx), Some(&1), "{counts:?}");
    }
}

mod worker_ownership;

#[test]
fn duplicate_body_checks_reject_stale_literal_includes() {
    let fixture = no_mistakes::test_support::rule_fixture_root("test-no-duplicate-bodies")
        .with_file_name("review")
        .join("include-scope");
    let saved = no_mistakes::test_support::materialize_saved_fixture(&fixture);
    let root = saved.path();
    let direct = crate::check_json_impl(crate::options::test_json_arg(serde_json::json!({
        "root": root
    })));
    let aggregate =
        crate::analyze_project_json_impl(crate::options::test_json_arg(serde_json::json!({
            "root": root, "reports": [{"type":"check"}]
        })));
    for error in [
        direct.unwrap_err().to_string(),
        aggregate.unwrap_err().to_string(),
    ] {
        assert!(error.contains("spec/missing.test.js"), "{error}");
    }
}
