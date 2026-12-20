#[test]
fn prepared_check_matches_standalone_for_lexically_masked_language_rules() {
    let root = repo_fixture(&["fixtures", "rules", "swift-csharp-lexical-masking"]);
    let options = json!({ "root": root.clone(), "config": ".no-mistakes.yml" });
    let standalone = parse_json(
        crate::check_json_impl(crate::options::test_json_arg(
            options.to_string(),
        ))
        .unwrap(),
    );
    let aggregate = parse_json(
        analyze_project_json_impl(crate::options::test_json_arg(
            json!({
                "root": root,
                "config": ".no-mistakes.yml",
                "reports": [{ "type": "check" }]
            })
            .to_string(),
        ))
        .unwrap(),
    );

    assert_eq!(aggregate["reports"][0]["result"], standalone);
    let rules = standalone["rules"].as_array().unwrap();
    assert!(rules.iter().any(|finding| {
        finding["rule"] == "swift-no-raw-print"
            && finding["file"] == "SwiftPrint.swift"
            && finding["line"] == 12
    }));
    assert!(rules.iter().any(|finding| {
        finding["rule"] == "csharp-no-async-void-delegate"
            && finding["file"] == "AsyncDelegate.cs"
            && finding["line"] == 11
    }));
    assert!(rules.iter().any(|finding| {
        finding["rule"] == "csharp-no-async-void-delegate"
            && finding["file"] == "AsyncDelegate.cs"
            && finding["line"] == 18
    }));
}

#[test]
fn check_json_reports_swift_max_lines_with_ast_code_lines_and_suppressions() {
    let root = repo_fixture(&["test-cases", "rules", "swift-max-lines-per-file", "fixture", "fail"]);
    let config = root.join(".no-mistakes.yml");
    let standalone = parse_json(
        crate::check_json_impl(crate::options::test_json_arg(
            json!({ "root": root, "config": config, "includeSuppressed": true }).to_string(),
        ))
        .unwrap(),
    );
    let rules = standalone["rules"].as_array().unwrap();
    let files: Vec<&str> = rules
        .iter()
        .map(|finding| finding["file"].as_str().unwrap())
        .collect();
    assert_eq!(
        files,
        vec![
            "MultilineString.swift",
            "OverLimit.swift",
            "sub/NestedOverLimit.swift",
        ],
        "{standalone}"
    );
    assert!(rules
        .iter()
        .all(|finding| finding["rule"] == "swift-max-lines-per-file"));
    let suppressed = standalone["suppressed"].as_array().unwrap();
    assert!(
        suppressed.iter().any(|item| item["file"] == "Suppressed.swift"),
        "{standalone}"
    );

    let normalized_root = no_mistakes::codebase::ts_resolver::normalize_path(&root);
    let parsed_config =
        no_mistakes::config::v2::load_v2_config(&normalized_root, Some(&config)).unwrap();
    let discovered = no_mistakes::codebase::ts_source::discover_files(&normalized_root, &[]);
    let library = no_mistakes::codebase::rules::swift_max_lines_per_file::check_with_files(
        &normalized_root,
        &parsed_config,
        &discovered,
    )
    .unwrap();
    assert_eq!(serde_json::to_value(library).unwrap(), standalone["rules"]);

    let aggregate = parse_json(
        analyze_project_json_impl(crate::options::test_json_arg(
            json!({
                "root": root,
                "config": config,
                "reports": [{ "type": "check", "includeSuppressed": true }]
            })
            .to_string(),
        ))
        .unwrap(),
    );
    assert_eq!(aggregate["reports"][0]["result"], standalone);
}

#[test]
fn check_json_routes_swift_max_lines_syntax_errors_by_unanalyzable_policy() {
    let fixture = repo_fixture(&["test-cases", "rules", "swift-max-lines-per-file"]);
    let root = fixture.join("fixture/syntax-error");
    for (config_name, expected_rules, expected_advisories) in [
        ("unanalyzable-report.yml", 2, 0),
        ("unanalyzable-advise.yml", 1, 1),
        ("unanalyzable-ignore.yml", 1, 1),
    ] {
        let result = parse_json(
            crate::check_json_impl(crate::options::test_json_arg(
                json!({
                    "root": root,
                    "config": fixture.join("configs").join(config_name),
                })
                .to_string(),
            ))
            .unwrap(),
        );
        assert_eq!(result["rules"].as_array().unwrap().len(), expected_rules, "{result}");
        assert_eq!(
            result["advisories"].as_array().unwrap().len(),
            expected_advisories,
            "{result}"
        );
    }
}
