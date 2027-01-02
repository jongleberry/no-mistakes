#[test]
fn sql_verdict_reports_have_independent_opt_in_sinks() {
    let root = repo_fixture(&[
        "test-cases",
        "rules",
        "postgres-require-query-annotation",
        "fixture",
        "provenance-advice",
    ]);
    let aggregate = parse_json(
        analyze_project_json_impl(crate::options::test_json_arg(json!({
            "root": root,
            "config": ".no-mistakes.yml",
            "reports": [
                {"type": "check", "includeSqlVerdicts": true},
                {"type": "check", "includeSqlVerdicts": false},
                {"type": "check", "includeSqlVerdicts": true}
            ]
        })))
        .unwrap(),
    );
    let first = &aggregate["reports"][0]["result"];
    let middle = &aggregate["reports"][1]["result"];
    let last = &aggregate["reports"][2]["result"];
    assert_eq!(first, last, "{aggregate}");
    assert_eq!(first["sqlVerdicts"].as_array().unwrap().len(), 5);
    assert!(middle.get("sqlVerdicts").is_none(), "{aggregate}");
    let mut without_verdicts = first.clone();
    without_verdicts
        .as_object_mut()
        .unwrap()
        .remove("sqlVerdicts");
    assert_eq!(&without_verdicts, middle);
    let standalone = parse_json(
        crate::check_json_impl(crate::options::test_json_arg(json!({
            "root": root,
            "config": ".no-mistakes.yml",
            "includeSqlVerdicts": true
        })))
        .unwrap(),
    );
    assert_eq!(*first, standalone);
}

#[test]
fn assembled_fragment_skip_counts_match_standalone_check() {
    let root = repo_fixture(&[
        "test-cases",
        "rules",
        "postgres-no-offset",
        "fixture",
        "assembled-fragments",
    ]);
    let standalone = parse_json(
        crate::check_json_impl(crate::options::test_json_arg(json!({
            "root": root,
            "config": ".no-mistakes.yml",
            "includeSqlVerdicts": true
        })))
        .unwrap(),
    );
    assert_eq!(
        standalone["sqlSkippedStatements"],
        json!({"postgres-no-offset": 3, "postgres-sql-shape-policy": 3})
    );
    let aggregate = parse_json(
        analyze_project_json_impl(crate::options::test_json_arg(json!({
            "root": root,
            "config": ".no-mistakes.yml",
            "reports": [{"type": "check", "includeSqlVerdicts": true}]
        })))
        .unwrap(),
    );
    assert_eq!(aggregate["reports"][0]["result"], standalone);
}

#[test]
fn readable_sql_advisories_keep_raw_verdict_codes_in_node_api() {
    let root = repo_fixture(&[
        "test-cases",
        "rules",
        "postgres-sql-verdicts",
        "fixture",
        "readable-advisories",
    ]);
    let report = parse_json(
        crate::check_json_impl(crate::options::test_json_arg(json!({
            "root": root,
            "config": ".no-mistakes.yml",
            "includeSqlVerdicts": true
        })))
        .unwrap(),
    );
    let advisories = report["advisories"].as_array().unwrap();
    assert_eq!(advisories.len(), 2);
    assert_eq!(advisories[0]["queryCause"], "opaque-sql-tail");
    assert_eq!(advisories[1]["queryCause"], "invalid-sql");
    for advisory in advisories {
        assert_eq!(
            advisory["affectedRules"],
            json!([
                "postgres-idempotent-insert",
                "postgres-no-offset",
                "postgres-sql-statement-policy"
            ])
        );
        let message = advisory["message"].as_str().unwrap();
        assert!(message.contains("application #1"));
        assert!(message.contains("application \"audit\" (#2)"));
        for forbidden in [
            "application #0",
            "opaque-sql-tail",
            "invalid-sql",
            "sql_placeholder_",
        ] {
            assert!(
                !message.contains(forbidden),
                "{forbidden} leaked in {message}"
            );
        }
    }
    assert!(advisories
        .iter()
        .any(|row| { row["message"].as_str().unwrap().contains("${\u{2026}}") }));
    let verdicts = report["sqlVerdicts"].as_array().unwrap();
    assert!(verdicts.iter().any(|row| {
        row["rule"] == "postgres-no-offset"
            && row["application"]["index"] == 0
            && row["residualReasons"] == json!(["opaque-sql-tail"])
    }));
}
