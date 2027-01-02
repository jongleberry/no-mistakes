use super::check_json_snapshot;
use no_mistakes::codebase::postgres::{
    extract_executed_postgres_sql, EmbeddedSqlOptions, ExecutedPostgresSource,
};
use std::path::PathBuf;

fn fixture_dir() -> PathBuf {
    check_json_snapshot::rules_path(
        "postgres-sql-statement-policy",
        "issues-8455-8456-8467",
        "fixture",
    )
}

#[test]
fn postgres_issues_8455_8456_8467_check_json_snapshot() {
    let base = fixture_dir();
    let matrix = base.join("matrix");
    let reports = check_json_snapshot::assert_saved_fixture_report(
        "postgres_issues_8455_8456_8467",
        &[
            (
                "issue_8455",
                base.join("issue-8455"),
                base.join("issue-8455/config.yml"),
            ),
            (
                "issue_8456",
                base.join("issue-8456"),
                base.join("issue-8456/config.yml"),
            ),
            (
                "issue_8467",
                base.join("issue-8467"),
                base.join("issue-8467/config.yml"),
            ),
            ("matrix", matrix.clone(), matrix.join("config.yml")),
            ("violations", matrix.clone(), matrix.join("violations.yml")),
        ],
        &[],
        &["--include-sql-verdicts"],
    );

    for key in ["issue_8455", "issue_8456", "issue_8467"] {
        let report = &reports[key]["report"];
        assert!(
            report["rules"].as_array().unwrap().is_empty(),
            "{key}: {report}"
        );
        assert!(
            report["advisories"].as_array().unwrap().is_empty(),
            "{key}: {report}"
        );
        let verdicts = report["sqlVerdicts"].as_array().unwrap();
        assert_eq!(verdicts.len(), 1, "{key}: {verdicts:?}");
        assert_eq!(verdicts[0]["status"], "proven-clear", "{key}: {verdicts:?}");
        assert_eq!(
            verdicts[0]["evidence"], "exhaustive-union",
            "{key}: {verdicts:?}"
        );
    }

    let matrix_report = &reports["matrix"]["report"];
    let matrix_rules = matrix_report["rules"].as_array().unwrap();
    let matrix_verdicts = matrix_report["sqlVerdicts"].as_array().unwrap();
    for clean in [
        "src/clean-metadata.mts",
        "src/clean-nested-ternary.mts",
        "src/clean-optional-clause.mts",
    ] {
        assert!(
            !matrix_rules.iter().any(|f| f["file"] == clean),
            "clean fixture {clean} had rule findings: {matrix_rules:?}"
        );
        let file_verdicts: Vec<_> = matrix_verdicts
            .iter()
            .filter(|v| v["file"] == clean)
            .collect();
        assert!(!file_verdicts.is_empty(), "no verdicts for {clean}");
        for v in file_verdicts {
            assert_eq!(v["status"], "proven-clear", "{clean}: {v:?}");
            assert!(
                v["evidence"] == "exhaustive-union" || v["evidence"] == "exact",
                "{clean}: {v:?}"
            );
        }
    }
    for abstain in [
        "src/abstain-metadata.mts",
        "src/abstain-nested-ternary.mts",
        "src/abstain-optional-clause.mts",
    ] {
        let file_verdicts: Vec<_> = matrix_verdicts
            .iter()
            .filter(|v| v["file"] == abstain)
            .collect();
        assert!(!file_verdicts.is_empty(), "no verdicts for {abstain}");
        for v in file_verdicts {
            assert_eq!(v["status"], "abstain", "{abstain}: {v:?}");
        }
    }

    let violations = reports["violations"]["report"]["rules"].as_array().unwrap();
    let nested_offsets: Vec<_> = violations
        .iter()
        .filter(|f| f["rule"] == "postgres-no-offset" && f["line"] == 27)
        .collect();
    assert_eq!(
        nested_offsets.len(),
        1,
        "only the gamma arm has OFFSET; correlation must exclude alpha and beta: {nested_offsets:?}"
    );
    assert!(
        nested_offsets[0]["message"]
            .as_str()
            .unwrap()
            .contains("p.table = 'gamma_accounts'"),
        "{nested_offsets:?}"
    );
    assert!(
        violations
            .iter()
            .any(|f| f["rule"] == "postgres-lock-ordering" && f["target"] != "unanalyzable"),
        "expected concrete lock-ordering violation on optional filter lock: {violations:?}"
    );
}

#[test]
fn postgres_issues_8455_8456_8467_exact_expanded_statements() {
    let base = fixture_dir();
    let extract = |rel: &str, import_spec: &str, types: &[&str]| {
        let path = base.join(rel);
        let sources = [ExecutedPostgresSource {
            file_name: path.to_string_lossy().into_owned(),
            source: std::fs::read_to_string(&path).unwrap(),
        }];
        let mut opts = EmbeddedSqlOptions::configured(import_spec, &[]);
        opts.executor_type_names = types.iter().map(|t| (*t).to_owned()).collect();
        extract_executed_postgres_sql(&sources, &opts).unwrap()
    };

    let s8455 = extract("issue-8455/src/lock.mts", "../types.mts", &[]);
    assert_eq!(
        s8455
            .iter()
            .filter_map(|s| s.sql_text.as_deref())
            .collect::<Vec<_>>(),
        [
            "LOCK TABLE crawls IN ACCESS EXCLUSIVE MODE",
            "LOCK TABLE crawl_chunks IN ACCESS EXCLUSIVE MODE",
        ]
    );

    let s8456 = extract("issue-8456/src/insert.mts", "@data-stores/psql", &[]);
    assert_eq!(
        s8456
            .iter()
            .filter_map(|s| s.sql_text.as_deref())
            .collect::<Vec<_>>(),
        [
            "INSERT INTO github_accounts (id,  user_id) VALUES (uuidv7(), $1)",
            "INSERT INTO linkedin_accounts ( user_id) VALUES ( $1)",
            "INSERT INTO x_accounts (id,  user_id) VALUES (DEFAULT, $1)",
        ]
    );

    let s8467 = extract(
        "issue-8467/src/lock.mts",
        "@data-stores/psql",
        &["TransactionQuery"],
    );
    let sql_8467: Vec<_> = s8467.iter().filter_map(|s| s.sql_text.as_deref()).collect();
    assert_eq!(sql_8467.len(), 6, "{sql_8467:?}");
    for provider in ["facebook", "github", "x"] {
        for filter in ["AND id = $2::uuid", ""] {
            let expected = format!(
                "SELECT id FROM {provider}_accounts WHERE updated_at < $1::timestamptz {filter} ORDER BY updated_at, id LIMIT 1 FOR UPDATE SKIP LOCKED"
            );
            assert!(
                sql_8467.contains(&expected.as_str()),
                "missing {expected} in {sql_8467:?}"
            );
        }
    }

    let opt = extract(
        "matrix/src/clean-optional-clause.mts",
        "@example/db",
        &["TransactionQuery"],
    );
    let count_at = |line: u32| {
        opt.iter()
            .filter(|s| s.line == line && s.incomplete_reason.is_none())
            .count()
    };
    assert_eq!(count_at(27), 6, "const optional filter: 3 * 2");
    assert_eq!(count_at(39), 6, "inline optional filter: 3 * 2");
    assert_eq!(
        count_at(54),
        6,
        "correlated optional filters: 3 * 2, not 12"
    );
    assert_eq!(count_at(69), 12, "two independent optional filters: 3 * 4");
    assert_eq!(count_at(97), 6, "all three shapes combined: 3 * 2");
    assert_eq!(count_at(110), 64, "at cap: 32 * 2 = 64");

    let abs = extract(
        "matrix/src/abstain-optional-clause.mts",
        "@example/db",
        &["TransactionQuery"],
    );
    assert!(
        abs.iter().all(|s| s.incomplete_reason.is_some()),
        "every abstain-optional-clause call must abstain: {abs:?}"
    );
}

#[test]
fn helper_expression_proofs_check_json_snapshot() {
    let root = check_json_snapshot::rules_path(
        "postgres-no-offset",
        "fixture",
        "helper-expression-proofs",
    );
    let reports = check_json_snapshot::assert_saved_fixture_report(
        "postgres_helper_expression_proofs",
        &[("helpers", root.clone(), root.join(".no-mistakes.yml"))],
        &[],
        &[],
    );
    let report = &reports["helpers"]["report"];
    let findings = report["rules"].as_array().unwrap();
    let advice = report["advisories"].as_array().unwrap();
    assert_eq!(findings.len(), 2);
    for file in ["select.mts", "guards.mts"] {
        assert!(findings
            .iter()
            .any(|site| site["file"] == file && site["target"] == "offset"));
    }
    assert_eq!(advice.len(), 7);
    assert!(advice.iter().all(|site| site["file"] == "controls.mts"));
}
