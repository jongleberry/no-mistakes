use super::{assert_saved_fixture_report, coverage_scoping_root};

#[test]
fn shadow_view_comments_check_json_snapshot() {
    let root = coverage_scoping_root()
        .with_file_name("schema-gap-policy")
        .join("view-comment-coverage");
    let cases = [
        "plain",
        "materialized",
        "table",
        "replacement",
        "replacement-strict",
        "repeated",
    ]
    .map(|name| (name, root.clone(), root.join(format!("{name}.yml"))));
    let output = assert_saved_fixture_report("shadow_view_comments", &cases, &[], &[]);
    for (case, line) in [("plain", 2), ("materialized", 3), ("replacement-strict", 2)] {
        let rules = output[case]["report"]["rules"].as_array().unwrap();
        assert_eq!(rules.len(), 1, "{case}: {rules:?}");
        assert_eq!(rules[0]["target"], "unanalyzable");
        assert_eq!(rules[0]["line"], line);
    }
    for case in ["table", "replacement", "repeated"] {
        assert_eq!(output[case]["exitCode"], 0, "{case}: {}", output[case]);
    }
}

#[test]
fn surviving_view_comments_check_json_snapshot() {
    let root = coverage_scoping_root()
        .with_file_name("schema-gap-policy")
        .join("view-comment-coverage");
    let cases = [
        ("complete", root.clone(), root.join("check.yml")),
        ("writes", root.clone(), root.join("writes.yml")),
        ("path", root.clone(), root.join("path.yml")),
        ("shadow", root.clone(), root.join("shadow.yml")),
    ];
    let output = assert_saved_fixture_report("surviving_view_comments", &cases, &[], &[]);
    let report = &output["complete"]["report"];
    assert_eq!(output["shadow"]["report"]["rules"], report["rules"]);
    let rules = report["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 2, "{report}");
    for target in ["view:summary", "materialized-view:totals"] {
        assert!(
            rules.iter().any(|finding| finding["target"] == target),
            "{report}"
        );
    }
    assert_eq!(report["warnings"], serde_json::json!([]));
    let writes = &output["writes"]["report"]["rules"];
    assert_eq!(output["path"]["report"]["rules"], *writes);
    let rules = writes.as_array().unwrap();
    assert_eq!(rules.len(), 2, "{writes}");
    for target in ["view:documented", "materialized-view:recorded"] {
        assert!(
            rules.iter().any(|finding| finding["target"] == target),
            "{writes}"
        );
    }
}

#[test]
fn comment_bindings_check_json_snapshot() {
    let root = coverage_scoping_root()
        .with_file_name("schema-gap-policy")
        .join("comment-bindings");
    let cases = [
        "role",
        "qualified",
        "later",
        "truncated",
        "overwrite",
        "other",
        "temp",
        "temp-public",
        "temp-direct",
        "copies",
        "unseen",
        "separate",
        "temp-unseen",
        "temp-away",
        "cleanup-role",
        "cleanup-temp",
        "fresh",
        "fresh-temp",
        "guarded",
        "prior",
    ]
    .map(|name| {
        let dir = if name == "separate" {
            root.with_file_name("comment-suppression")
        } else {
            root.clone()
        };
        let config = dir.join(format!("{name}.yml"));
        (name, dir, config)
    });
    let output = assert_saved_fixture_report("comment_bindings", &cases, &[], &[]);
    for case in ["qualified", "later", "overwrite", "temp-away"] {
        assert_eq!(output[case]["exitCode"], 0, "{case}: {}", output[case]);
    }
    for case in ["cleanup-role", "cleanup-temp", "fresh", "fresh-temp"] {
        assert_eq!(output[case]["exitCode"], 0, "{case}: {}", output[case]);
    }
    for case in ["temp", "temp-direct"] {
        let findings = output[case]["report"]["rules"].as_array().unwrap();
        for target in ["table:items", "column:items.id"] {
            assert!(
                findings.iter().any(|finding| finding["target"] == target),
                "{case}: {findings:?}"
            );
        }
    }
    let copies = output["copies"]["report"]["rules"].as_array().unwrap();
    for target in ["column:inherited.id", "column:excluded.id"] {
        assert!(copies.iter().any(|finding| finding["target"] == target));
    }
    for line in [7, 8] {
        assert!(copies.iter().any(|finding| finding["line"] == line));
    }
    for (case, lines) in [
        ("separate", vec![5]),
        ("guarded", vec![2, 3]),
        ("prior", vec![2, 3]),
        ("unseen", vec![2, 3, 6, 7]),
        ("temp-unseen", vec![8, 9]),
    ] {
        let findings = output[case]["report"]["rules"].as_array().unwrap();
        assert_eq!(findings.len(), lines.len(), "{case}: {findings:?}");
        for line in lines {
            assert!(findings.iter().any(|finding| finding["line"] == line));
        }
    }
    for case in ["role", "truncated", "other", "temp-public"] {
        let findings = output[case]["report"]["rules"].as_array().unwrap();
        assert!(!findings.is_empty(), "{case}");
        assert!(
            findings
                .iter()
                .all(|finding| finding["target"] == "unanalyzable"),
            "{case}: {findings:?}"
        );
    }
}

#[test]
fn auxiliary_comments_check_json_snapshot() {
    let root = coverage_scoping_root()
        .with_file_name("schema-gap-policy")
        .join("auxiliary-comments");
    let cases = [
        "array-columns-all",
        "array-columns-function",
        "array-columns-matview",
        "array-columns-sequence",
        "array-columns-type",
        "array-columns-view",
        "comments-external-view",
        "comments-matview",
        "comments-table-only",
        "comments-view",
    ]
    .map(|name| (name, root.clone(), root.join(format!("{name}.yml"))));
    let output = assert_saved_fixture_report("auxiliary_comments", &cases, &[], &[]);
    for case in [
        "array-columns-all",
        "array-columns-function",
        "array-columns-matview",
        "array-columns-sequence",
        "array-columns-type",
        "array-columns-view",
    ] {
        assert_eq!(output[case]["exitCode"], 1, "{case}: {}", output[case]);
        let rules = output[case]["report"]["rules"].as_array().unwrap();
        assert!(
            rules.iter().any(|finding| {
                finding["rule"] == "postgres-array-columns"
                    && finding["target"] == "column:orders.tags"
            }),
            "{case}: {rules:?}"
        );
        assert_eq!(
            output[case]["report"]["warnings"],
            serde_json::json!([]),
            "{case}: {}",
            output[case]["report"]
        );
    }
    assert_eq!(output["comments-table-only"]["exitCode"], 0);
    for case in [
        "comments-view",
        "comments-matview",
        "comments-external-view",
    ] {
        assert_eq!(output[case]["exitCode"], 1, "{case}: {}", output[case]);
        let rules = output[case]["report"]["rules"].as_array().unwrap();
        assert!(
            rules
                .iter()
                .any(|finding| finding["rule"] == "postgres-required-comments"
                    && finding["target"] == "unanalyzable"),
            "{case}: {rules:?}"
        );
    }
}
