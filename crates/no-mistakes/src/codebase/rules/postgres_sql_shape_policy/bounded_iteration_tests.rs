use super::shape_tests::config_yaml;
use super::{check_with_files, compile_options, BannedShapes, Options, RULE_ID};
use std::path::PathBuf;

// Output cases moved to cli_postgres_snapshot_sql_shape_policy.

fn fixture(name: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/rules/postgres-sql-shape-policy/fixture")
            .join(name),
    )
}

/// (line, target) for every finding.
fn found(name: &str, yaml: &str, file: &str) -> Vec<(usize, String)> {
    let root = fixture(name);
    let mut found: Vec<_> = check_with_files(&root, &config_yaml(yaml), &[root.join(file)])
        .unwrap()
        .into_iter()
        .map(|finding| {
            assert_eq!(finding.rule, RULE_ID);
            (finding.line, finding.target.unwrap())
        })
        .collect();
    found.sort();
    found
}

fn at(findings: &[(usize, &str)]) -> Vec<(usize, String)> {
    findings
        .iter()
        .map(|(line, target)| (*line, target.to_string()))
        .collect()
}

#[test]
fn an_implicit_fetch_is_reported_at_the_fetch_clause() {
    // `FETCH FIRST ROW ONLY` writes no count, so the finding points at the FETCH keyword (a
    // line-level suppression beside it applies), not at the start of the query.
    let none = "sqlInclude: ['sql/**/*.sql']\nbannedShapes: [literal-limit]\nshapeOptions:\n  \
                literalLimit:\n    allowedValues: []\n";
    assert_eq!(
        found("fail-bounded-iteration", none, "sql/002.sql"),
        at(&[(3, "literal-limit"), (6, "literal-limit")])
    );
}

#[test]
fn transparent_zero_counts_skip_keyset_sweeps_without_reclassifying_literals() {
    // This rule helper returns raw findings; request-level suppression is tested separately.
    assert_eq!(
        found(
            "semantic-zero",
            "sqlInclude: ['sql/**/*.sql']\nbannedShapes: [literal-limit, keyset-only-sweep]\n",
            "sql/pages.sql"
        ),
        at(&[
            (6, "literal-limit"),
            (23, "keyset-only-sweep"),
            (24, "keyset-only-sweep"),
            (25, "keyset-only-sweep"),
            (26, "keyset-only-sweep"),
            (28, "keyset-only-sweep"),
            (29, "literal-limit"),
            (31, "keyset-only-sweep")
        ])
    );
}

#[test]
fn unanalyzable_sql_names_an_enabled_iteration_shape() {
    let shapes = |literal, sweep| BannedShapes {
        literal_limit: literal,
        keyset_only_sweep: sweep,
        ..Default::default()
    };
    assert_eq!(shapes(true, true).unanalyzable_target(), "literal-limit");
    assert_eq!(
        shapes(false, true).unanalyzable_target(),
        "keyset-only-sweep"
    );
}

#[test]
fn unanalyzable_sql_names_the_lookup_shape_when_it_is_the_only_one() {
    let shapes = BannedShapes {
        lookup_insert_before_read: true,
        ..Default::default()
    };
    assert_eq!(shapes.unanalyzable_target(), "lookup-insert-before-read");
}

#[test]
fn lookup_tables_are_validated() {
    let error = |yaml: &str| {
        compile_options(&serde_yaml::from_str::<Options>(yaml).unwrap())
            .err()
            .unwrap()
            .to_string()
    };
    let missing = error("bannedShapes: [lookup-insert-before-read]");
    assert!(missing.contains("requires lookupTables"), "{missing}");
    let invalid = error("bannedShapes: [lookup-insert-before-read]\nlookupTables: ['']");
    assert!(invalid.contains("invalid lookupTables entry"), "{invalid}");
}

#[test]
fn shape_options_are_validated() {
    let error = |yaml: &str| {
        compile_options(&serde_yaml::from_str::<Options>(yaml).unwrap())
            .err()
            .unwrap()
            .to_string()
    };
    let negative = error("shapeOptions: {literalLimit: {allowedValues: [1, -2]}}");
    assert!(
        negative.contains("allowedValues: negative value -2"),
        "{negative}"
    );
    let predicate = error("shapeOptions: {keysetOnlySweep: {nonSelectivePredicates: [' ']}}");
    assert!(
        predicate.contains("nonSelectivePredicates: empty string"),
        "{predicate}"
    );
    let table = error("shapeOptions: {keysetOnlySweep: {ignoreTables: ['']}}");
    assert!(table.contains("ignoreTables: empty string"), "{table}");
    assert!(compile_options(&Options::default()).is_ok());
    // An unparseable predicate is still compared textually.
    assert!(compile_options(
        &serde_yaml::from_str::<Options>(
            "shapeOptions: {keysetOnlySweep: {nonSelectivePredicates: ['(((']}}"
        )
        .unwrap()
    )
    .is_ok());
}
