use super::{assert_saved_fixture_report, coverage_scoping_root};

#[test]
fn surviving_view_comments_check_json_snapshot() {
    let root = coverage_scoping_root()
        .with_file_name("schema-gap-policy")
        .join("view-comment-coverage");
    let cases = [("complete", root.clone(), root.join("check.yml"))];
    let output = assert_saved_fixture_report("surviving_view_comments", &cases, &[], &[]);
    let report = &output["complete"]["report"];
    let rules = report["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 2, "{report}");
    for target in ["view:summary", "materialized-view:totals"] {
        assert!(
            rules.iter().any(|finding| finding["target"] == target),
            "{report}"
        );
    }
    assert_eq!(report["warnings"], serde_json::json!([]));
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
