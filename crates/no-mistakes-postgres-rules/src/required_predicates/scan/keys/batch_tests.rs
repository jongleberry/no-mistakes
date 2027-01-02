use super::*;

fn evaluate_fixture_statements() -> serde_json::Value {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/napi/postgres-require-matches");
    let mut request: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("matches.json")).unwrap()).unwrap();
    let statements: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(dir.join("statements.json")).unwrap())
            .unwrap();
    request["inputs"] = statements;
    let batch: MatchBatch = serde_json::from_value(request).unwrap();
    serde_json::to_value(evaluate_matches(batch).unwrap()).unwrap()
}

#[test]
fn judges_each_statement_and_keeps_unprojected_reads_incomplete() {
    let reports = evaluate_fixture_statements();
    let by_name = |name: &str| {
        reports
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["fileName"] == name)
            .unwrap_or_else(|| panic!("missing {name}"))
    };

    for name in [
        "set-local",
        "set-constraints",
        "copy-from",
        "explain-plan-only",
        "explain-analyse-false-plan-only",
        "explain-analyse-off-plan-only",
        "explain-analyse-zero-plan-only",
        "explain-analyze-false-plan-only",
        "explain-analyze-off-plan-only",
        "explain-analyze-zero-plan-only",
    ] {
        let r = by_name(name);
        assert_eq!(r["status"], "noProtectedReads", "{name}: {r}");
        assert_eq!(r["incompleteReasons"], serde_json::json!([]), "{name}: {r}");
    }

    for name in [
        "copy-query-valid",
        "explain-analyze-valid",
        "explain-analyse-valid",
        "set-before-valid",
    ] {
        let r = by_name(name);
        assert_eq!(r["status"], "valid", "{name}: {r}");
        assert_eq!(r["protectedReads"], 1, "{name}: {r}");
        assert_eq!(r["matchedReads"], 1, "{name}: {r}");
        assert_eq!(r["incompleteReasons"], serde_json::json!([]), "{name}: {r}");
    }

    for name in [
        "explain-analyze-violation",
        "explain-analyse-violation",
        "explain-analyse-unparenthesized-violation",
        "explain-analyse-mixed-case-multiline-violation",
        "explain-analyse-true-violation",
        "explain-analyse-on-violation",
        "explain-analyse-one-violation",
        "explain-analyze-on-violation",
        "explain-analyze-one-violation",
    ] {
        let r = by_name(name);
        assert_eq!(r["status"], "violation", "{name}: {r}");
        assert_eq!(r["protectedReads"], 1, "{name}: {r}");
        assert_eq!(r["matchedReads"], 0, "{name}: {r}");
        assert_eq!(r["incompleteReasons"], serde_json::json!([]), "{name}: {r}");
    }
    assert_eq!(
        by_name("explain-analyse-mixed-case-multiline-violation")["violations"][0]["line"],
        6
    );

    let violation_before_copy = by_name("violation-before-copy");
    assert_eq!(violation_before_copy["status"], "violation");
    assert_eq!(
        violation_before_copy["incompleteReasons"],
        serde_json::json!(["incomplete-query"])
    );

    for name in [
        "select-then-copy-table",
        "copy-table-alone",
        "execute-alone",
        "call-alone",
        "explain-unknown-option",
        "explain-analyze-unlisted-option",
        "explain-analyse-unlisted-option",
        "explain-analyze-execute",
        "do-empty",
        "valid-before-copy",
        "copy-before-valid",
        "valid-before-execute",
        "execute-before-valid",
        "valid-before-call",
        "call-before-valid",
        "valid-before-do",
        "do-before-valid",
    ] {
        let r = by_name(name);
        assert_eq!(r["status"], "incomplete", "{name}: {r}");
        assert_eq!(
            r["incompleteReasons"],
            serde_json::json!(["incomplete-query"]),
            "{name}: {r}"
        );
    }

    let do_read = by_name("do-perform-read");
    assert_eq!(do_read["status"], "incomplete");
    assert_eq!(
        do_read["incompleteReasons"],
        serde_json::json!(["parse-error"])
    );

    let comment = by_name("comment-only");
    assert_eq!(comment["status"], "incomplete");
    assert_eq!(
        comment["incompleteReasons"],
        serde_json::json!(["no-statement"])
    );
}
