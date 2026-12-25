use super::check_json_snapshot;
use no_mistakes::codebase::postgres::{
    extract_executed_postgres_sql, EmbeddedSqlOptions, ExecutedPostgresSource,
};
use std::path::PathBuf;

fn fixture_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/postgres/sql-const-catalogs")
}

#[test]
fn postgres_sql_const_catalogs_check_json_snapshot() {
    let root = fixture_dir();
    let reports = check_json_snapshot::assert_saved_fixture_report(
        "postgres_sql_const_catalogs",
        &[
            ("verdicts", root.clone(), root.join(".no-mistakes.yml")),
            ("violations", root.clone(), root.join("violations.yml")),
        ],
        &[],
        &["--include-sql-verdicts"],
    );

    let verdicts = reports["verdicts"]["report"]["sqlVerdicts"]
        .as_array()
        .unwrap();
    assert!(!verdicts.iter().any(|v| v["file"] == "excluded/ignored.ts"));
    let by_file = |file: &str| -> Vec<&str> {
        verdicts
            .iter()
            .filter(|v| v["file"] == file)
            .map(|v| v["status"].as_str().unwrap())
            .collect()
    };
    assert_eq!(
        by_file("issue-8524-object-keys.ts"),
        ["proven-clear", "abstain", "abstain", "abstain", "abstain"]
    );
    assert_eq!(by_file("issue-8524-shadowed-object.ts"), ["abstain"]);
    assert_eq!(
        by_file("issue-8532-filter-map-join.ts"),
        [
            "proven-clear",
            "proven-clear",
            "abstain",
            "abstain",
            "abstain"
        ]
    );
    assert_eq!(
        by_file("issue-8533-catalog-index.ts"),
        [
            "proven-clear",
            "abstain",
            "abstain",
            "abstain",
            "abstain",
            "abstain"
        ]
    );
    assert_eq!(
        by_file("issue-8534-const-object-prop.ts"),
        ["proven-clear", "abstain", "abstain", "abstain"]
    );
    assert_eq!(
        by_file("issue-8541-imported-tuple.mts"),
        ["proven-clear", "abstain", "abstain", "abstain", "abstain"]
    );
    assert_eq!(
        by_file("issue-8543-builder-text.mts"),
        [
            "proven-clear",
            "proven-clear",
            "proven-clear",
            "abstain",
            "abstain",
            "abstain",
            "abstain",
            "abstain",
            "abstain",
        ]
    );

    let violation_rules = reports["violations"]["report"]["rules"].as_array().unwrap();
    assert!(violation_rules
        .iter()
        .any(|f| f["file"] == "violations-offset.ts" && f["rule"] == "postgres-no-offset"));
    assert!(violation_rules.iter().any(|f| {
        f["file"] == "violations-policy.mts" && f["rule"] == "postgres-sql-statement-policy"
    }));
}

#[test]
fn postgres_sql_const_catalogs_exact_paired_expansions() {
    let root = fixture_dir();
    let check_sql = |files: &[&str], spec: &str, types: &[&str], expected: &[&str]| {
        let sources: Vec<_> = files
            .iter()
            .map(|file| {
                let path = root.join(file);
                ExecutedPostgresSource {
                    file_name: path.to_string_lossy().into_owned(),
                    source: std::fs::read_to_string(&path).unwrap(),
                }
            })
            .collect();
        let mut opts = EmbeddedSqlOptions::configured(spec, &[]);
        opts.executor_type_names = types.iter().map(|t| (*t).to_owned()).collect();
        let extracted = extract_executed_postgres_sql(&sources, &opts).unwrap();
        let first_line = extracted[0].line;
        let sql: Vec<&str> = extracted
            .iter()
            .filter(|s| s.line == first_line)
            .filter_map(|s| s.sql_text.as_deref())
            .collect();
        assert_eq!(sql, expected, "{files:?}");
    };
    check_sql(
        &["issue-8524-object-keys.ts"],
        "db",
        &["QueryExecutor"],
        &[
            "SELECT id FROM retained_items_red ORDER BY id LIMIT $1",
            "SELECT id FROM retained_items_blue ORDER BY id LIMIT $1",
        ],
    );
    check_sql(
        &["issue-8532-filter-map-join.ts"],
        "@data-stores/psql",
        &[],
        &["SELECT * FROM (SELECT id FROM cats UNION ALL SELECT id FROM dogs) u ORDER BY id"],
    );
    check_sql(
        &["issue-8533-catalog-index.ts"],
        "@data-stores/psql",
        &[],
        &[
            "SELECT cat_id FROM cats WHERE id = $1",
            "SELECT dog_id FROM dogs WHERE id = $1",
        ],
    );
    check_sql(
        &["issue-8534-const-object-prop.ts"],
        "@data-stores/psql",
        &[],
        &[
            "SELECT cat_id FROM cats WHERE id = $1",
            "SELECT dog_id FROM dogs WHERE id = $1",
        ],
    );
}
