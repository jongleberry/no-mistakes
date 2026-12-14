#[test]
fn prepared_postgres_catalog_bounds_match_standalone() {
    let fixture = category_fixture("rules", "postgres-bounded-statements");
    for (directory, config, expected) in [
        ("catalog-resolution", "key-resolution.yml", 5),
        ("catalog-resolution", "key-operators.yml", 2),
        ("catalog-resolution", "key-booleans.yml", 1),
        ("catalog-resolution", "view-bounds.yml", 1),
        ("catalog-resolution", "view-allow.yml", 0),
        ("catalog-resolution", "view-suppression.yml", 0),
        ("catalog-resolution-identity", "view-identity.yml", 1),
        ("schemaless-key-resolution", "qualified-bare-tables.yml", 3),
        ("column-policy", "../../configs/column-bounds.yml", 6),
        ("../materialized-bodies/probes", "off.yml", 0),
        ("../materialized-bodies/probes", "advise.yml", 0),
        ("../materialized-bodies/probes", "report.yml", 17),
        (
            "column-policy",
            "../../configs/column-bounds-composite-prefix.yml",
            1,
        ),
        ("column-policy", "../../configs/recursive-depth.yml", 10),
        ("join-roots", "valid.yml", 22),
        ("fixedpoint", "valid.yml", 27),
        ("issue-3037", "valid.yml", 3),
        ("issue-3037", "cte-valid.yml", 0),
        ("root-proofs", "valid.yml", 18),
        ("root-proofs", "invalid.yml", 19),
        ("../statement-groups/fixture", "valid.yml", 7),
        ("../statement-groups/fixture", "controls.yml", 6),
        ("../statement-groups/fixture", "embedded.yml", 4),
        ("../statement-groups/fixture", "embedded-with-extra.yml", 4),
        ("../statement-groups/fixture", "variant-prefix.yml", 1),
        ("../statement-groups/fixture", "repeated-helper.yml", 2),
        ("../variants/correlated-append", ".no-mistakes.yml", 1),
        ("../variants/correlated-append", "undeclared.yml", 2),
        ("../variants/correlated-append", "advise.yml", 0),
    ] {
        let root = fixture.join(directory);
        let standalone = parse_json(
            crate::check_json_impl(crate::options::test_json_arg(
                json!({"root": root, "config": config, "includeSqlVerdicts": true}),
            ))
            .unwrap(),
        );
        let aggregate = parse_json(
            analyze_project_json_impl(crate::options::test_json_arg(json!({
                "root": root, "config": config,
                "reports": [{"type": "check", "includeSqlVerdicts": true}]
            })))
            .unwrap(),
        );
        assert_eq!(
            standalone["rules"].as_array().unwrap().len(),
            expected,
            "{config}"
        );
        assert_eq!(aggregate["reports"][0]["result"], standalone, "{config}");
    }
}

#[test]
fn prepared_postgres_schema_gap_policy_matches_standalone() {
    let root = analysis_fixture("postgres-catalog-supplement/schema-gap-policy");
    for (config, expected) in [("schema-gap-report.yml", 0), ("schema-gap-error.yml", 1)] {
        let standalone = parse_json(
            crate::check_json_impl(crate::options::test_json_arg(
                json!({"root": root, "config": config}),
            ))
            .unwrap(),
        );
        let aggregate = parse_json(
            analyze_project_json_impl(crate::options::test_json_arg(json!({
                "root": root, "config": config, "reports": [{"type": "check"}]
            })))
            .unwrap(),
        );
        assert_eq!(standalone["rules"].as_array().unwrap().len(), expected);
        assert_eq!(aggregate["reports"][0]["result"], standalone, "{config}");
    }
}

#[test]
fn prepared_postgres_missing_supplement_matches_standalone() {
    let root = repo_fixture(&[
        "test-cases",
        "codebase-analysis",
        "postgres-catalog-supplement",
        "optional-file",
    ]);
    for (config, expected) in [
        ("bounded.yml", 0),
        ("missing.yml", 1),
        ("mixed.yml", 2),
        ("writes.yml", 3),
        ("counts.yml", 3),
        ("trigger.yml", 1),
    ] {
        let standalone = parse_json(
            crate::check_json_impl(crate::options::test_json_arg(
                json!({"root": root, "config": config}),
            ))
            .unwrap(),
        );
        let aggregate = parse_json(
            analyze_project_json_impl(crate::options::test_json_arg(json!({
                "root": root, "config": config, "reports": [{"type": "check"}]
            })))
            .unwrap(),
        );
        assert_eq!(standalone["rules"].as_array().unwrap().len(), expected);
        assert!(standalone["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|warning| { warning.as_str().unwrap().contains("absent.json") }));
        assert_eq!(aggregate["reports"][0]["result"], standalone, "{config}");
    }
}
