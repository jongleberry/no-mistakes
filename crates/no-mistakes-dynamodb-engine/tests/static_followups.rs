use no_mistakes_dynamodb_engine::{
    evaluate::{evaluate_facts, DynamodbAccessSafetyOptions},
    extract_file_facts,
    facts::DynamoFileFacts,
};
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/dynamodb-access-safety/fixture/static-followups")
}

fn facts(file: &str) -> DynamoFileFacts {
    let path = root().join(file);
    let source = std::fs::read_to_string(&path).unwrap();
    extract_file_facts(&path, file, &source, &[]).unwrap()
}

fn targets(file: &str) -> Vec<(usize, String)> {
    let config = root().join(file).parent().unwrap().join(".no-mistakes.yml");
    let raw: serde_yaml::Value =
        serde_yaml::from_str(&std::fs::read_to_string(config).unwrap()).unwrap();
    let options: DynamodbAccessSafetyOptions =
        serde_yaml::from_value(raw["rules"][0]["options"].clone()).unwrap();
    let facts = facts(file);
    assert_eq!(facts.parse_error, None);
    let evaluation = evaluate_facts(
        "dynamodb-access-safety",
        &[facts],
        options.schema.as_ref(),
        &options,
    )
    .unwrap();
    let mut findings: Vec<_> = evaluation
        .findings
        .into_iter()
        .map(|finding| (finding.line, finding.target.unwrap()))
        .collect();
    findings.sort();
    findings
}

#[test]
fn key_clauses_reject_trailing_operators_without_rejecting_value_placeholders() {
    for (file, start) in [("conditions/queries.ts", 5), ("conditions/queries.rs", 2)] {
        let expected: Vec<_> = (start..start + 5)
            .map(|line| (line, "invalid-key-condition".to_string()))
            .collect();
        assert_eq!(targets(file), expected, "{file}");
    }
}

#[test]
fn paginator_arguments_visit_nested_sends_once_and_keep_paginator_diagnostics() {
    for (path, scans, paginators) in [
        ("paginators/calls.ts", vec![7, 13, 15], vec![6, 11]),
        ("paginators/nested.rs", vec![5, 10], vec![3]),
    ] {
        let extracted = facts(path);
        let mut lines: Vec<_> = extracted
            .operations
            .iter()
            .filter(|op| op.operation == no_mistakes_dynamodb_engine::facts::DynamoOpKind::Scan)
            .map(|op| op.line)
            .collect();
        lines.sort_unstable();
        assert_eq!(lines, scans, "{path}");
        let mut expected: Vec<_> = scans
            .into_iter()
            .map(|line| (line, "scan".to_owned()))
            .collect();
        expected.extend(
            paginators
                .into_iter()
                .map(|line| (line, "unbounded-paginator".to_owned())),
        );
        expected.sort();
        assert_eq!(targets(path), expected, "{path}");
    }
}

#[test]
fn alternatives_preserve_invalid_indexes_and_only_reachable_scans() {
    let ts = targets("joins/commands.ts");
    assert_eq!(
        ts,
        [
            (8, "invalid-index".into()),
            (8, "invalid-index".into()),
            (20, "scan".into()),
            (37, "scan".into())
        ]
    );
    let rust = targets("joins/builders.rs");
    assert_eq!(
        rust.iter()
            .filter(|(_, target)| target == "invalid-index")
            .count(),
        3
    );
}

#[test]
fn each_language_still_reports_its_own_parse_failure_and_scan() {
    for ext in ["ts", "rs"] {
        let broken = facts(&format!("languages/broken.{ext}"));
        let report = facts(&format!("languages/report.{ext}"));
        assert!(broken.parse_error.is_some());
        assert!(report.parse_error.is_none());
        assert_eq!(report.operations.len(), 1);
        assert_eq!(
            report.operations[0].operation,
            no_mistakes_dynamodb_engine::facts::DynamoOpKind::Scan
        );
    }
}

#[test]
fn review_paths_keep_only_reachable_violations() {
    assert_eq!(
        targets("cycles/later.rs"),
        [
            (10, "gsi-strong-read".into()),
            (22, "gsi-strong-read".into())
        ]
    );
    assert_eq!(
        targets("cycles/cycles.rs"),
        [
            (4, "scan".into()),
            (11, "gsi-strong-read".into()),
            (19, "gsi-strong-read".into())
        ]
    );
    assert_eq!(
        targets("results/guards.rs"),
        [
            (4, "scan".into()),
            (8, "scan".into()),
            (11, "gsi-strong-read".into()),
            (14, "gsi-strong-read".into()),
            (27, "scan".into())
        ]
    );
    assert_eq!(
        targets("results/nested.rs"),
        [(29, "gsi-strong-read".into())]
    );
    assert_eq!(targets("results/tail.rs"), [(2, "gsi-strong-read".into())]);
    assert_eq!(
        targets("results/results.rs"),
        [(11, "invalid-index".into())]
    );
    assert_eq!(
        targets("completion/completion.rs"),
        [
            (2, "invalid-index".into()),
            (19, "invalid-index".into()),
            (30, "invalid-index".into())
        ]
    );
    assert_eq!(
        targets("futures/named.rs"),
        [(7, "invalid-index".into()), (20, "invalid-index".into())]
    );
    assert_eq!(
        targets("exits/paths.rs"),
        [
            (6, "invalid-index".into()),
            (25, "invalid-index".into()),
            (32, "invalid-index".into())
        ]
    );
    assert_eq!(
        targets("review/builders.rs"),
        [
            (6, "invalid-index".into()),
            (14, "gsi-strong-read".into()),
            (28, "gsi-strong-read".into()),
        ]
    );
    assert_eq!(
        targets("review/commands.ts"),
        [
            (8, "scan".into()),
            (24, "scan".into()),
            (30, "scan".into()),
            (51, "scan".into()),
        ]
    );
}
