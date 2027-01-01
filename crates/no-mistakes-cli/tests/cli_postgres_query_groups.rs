use std::path::Path;
use std::process::Command;

fn check(case: &str, format: &str, args: &[&str], code: i32) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check/postgres-query-groups")
        .join(case);
    let output = Command::new(env!("CARGO_BIN_EXE_no-mistakes"))
        .args(["check", "--root"])
        .arg(root)
        .args(["--timeout", "0", "--lock-timeout", "0", "--format", format])
        .args(args)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(code), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn postgres_query_groups_keep_rule_rows_and_selectors() {
    let human = check("example", "human", &[], 0);
    assert_eq!(human.matches("query.ts:4").count(), 1, "{human}");
    insta::assert_snapshot!("unreadable_query", human);
    let report: serde_json::Value =
        serde_json::from_str(&check("example", "json", &[], 0)).unwrap();
    assert_eq!(report["advisories"].as_array().unwrap().len(), 4);
    assert!(report["rules"].as_array().unwrap().is_empty());
    assert!(report.get("sqlVerdicts").is_none());

    let selected = check(
        "example",
        "human",
        &[
            "--only",
            "postgres-lock-reason",
            "--only",
            "postgres-no-offset",
        ],
        0,
    );

    assert!(
        selected
            .lines()
            .any(|line| line.ends_with("Affected rules: postgres-lock-reason, postgres-no-offset")),
        "{selected}"
    );
}

#[test]
fn postgres_query_groups_keep_blockers_and_same_line_calls() {
    let human = check("edges", "human", &[], 1);
    assert_eq!(human.matches("query.ts:5").count(), 2, "{human}");
    assert!(
        !human.contains("postgres-no-duplicate-keyed-lookups"),
        "{human}"
    );
    insta::assert_snapshot!("unreadable_query_edges", human);
    let blocked = check(
        "edges",
        "human",
        &[
            "--only",
            "postgres-lock-reason",
            "--only",
            "postgres-explain-write-rollback",
        ],
        1,
    );
    assert!(
        blocked.contains(
            "Review locks: postgres-lock-reason, advisory postgres-explain-write-rollback"
        ),
        "{blocked}"
    );
    let report: serde_json::Value =
        serde_json::from_str(&check("edges", "json", &["--include-suppressed"], 1)).unwrap();
    let rules = report["rules"].as_array().unwrap();
    assert!(rules
        .iter()
        .any(|f| f["line"] == 13 && f["rule"] == "postgres-no-offset"));
    assert!(rules
        .iter()
        .any(|f| f["line"] == 5 && f["rule"] == "postgres-lock-reason"));
    assert!(!rules.iter().any(|f| f["line"] == 12));
    assert!(report["suppressed"]
        .as_array()
        .unwrap()
        .iter()
        .any(|f| f["line"] == 12 && f["rule"] == "postgres-lock-reason"));
}
