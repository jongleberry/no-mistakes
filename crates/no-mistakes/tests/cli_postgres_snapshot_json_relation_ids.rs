use super::check_json_snapshot::{
    assert_saved_fixture, assert_saved_fixture_report, rules_path,
};
use std::path::PathBuf;

fn repo_rel(rel: &str) -> PathBuf {
    no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(rel),
    )
}

#[test]
fn postgres_json_relation_ids_check_json_snapshot() {
    let rule = "postgres-json-relation-ids";
    // Advisory rule: asserted findings are report.advisories and exitCode stays 0.
    let mut cases = [
        ("fail_guidance", "fail", "ids.yml"),
        ("mapped_fk", "mapped-fk", "ids.yml"),
        ("wrong_fk", "wrong-fk", "ids.yml"),
        ("unmapped", "unmapped", "ids.yml"),
        ("ignored", "ignored", "ids.yml"),
        ("edges", "edges", "ids.yml"),
        ("allow_baseline", "allow", "ids.yml"),
        // Findings stay on orders.
        ("allow_table", "allow", "allow-table.yml"),
        ("quoted_allow_table", "allow", "quoted-allow-table.yml"),
        // Targets must include orders.extra and invoice_revisions.changes.
        ("allow_column", "allow", "allow-column.yml"),
        ("quoted_allow_column", "allow", "quoted-allow-column.yml"),
        (
            "ambiguous_column_allow",
            "ambiguous-column-allow",
            "ambiguous-column-allow.yml",
        ),
        (
            "mixed_column_allow",
            "mixed-column-allow",
            "mixed-column-allow.yml",
        ),
        ("syntax_pass", "syntax-pass", "ids.yml"),
        ("syntax_fail", "syntax-fail", "ids.yml"),
        ("wrappers_fail", "wrappers-fail", "ids.yml"),
        ("wrappers_pass", "wrappers-pass", "ids.yml"),
        // One target must be table:orders.
        ("wildcards", "wildcards", "ids.yml"),
        ("conflict_fail", "conflict-fail", "ids.yml"),
        ("conflict_pass", "conflict-pass", "ids.yml"),
        ("constructor_text", "constructor-text", "ids.yml"),
        ("literal_keys", "literal-keys", "ids.yml"),
        ("opaque_keys", "opaque-keys", "ids.yml"),
        ("positional", "positional", "positional.yml"),
        (
            "missing_ordinals",
            "missing-ordinals",
            "missing-ordinals.yml",
        ),
        ("fingerprint_keys", "fingerprint", "fingerprint.yml"),
        (
            "fingerprint_allow_column",
            "fingerprint",
            "fingerprint-column.yml",
        ),
        (
            "fingerprint_allow_table",
            "fingerprint",
            "fingerprint-table.yml",
        ),
        // Empty fingerprint regex is valid and matches every column name.
        ("fingerprint_empty", "fingerprint", "fingerprint-empty.yml"),
        ("expression_index", "expression-index", "expression.yml"),
        // Omitted sqlInclude still scans db/fail.sql.
        ("defaults_scan_sql", "defaults", "defaults.yml"),
        // Omitted sqlInclude scans every SQL file, so this root has no SQL.
        ("id_pattern_only", "pattern-only", "id-pattern-only.yml"),
        ("empty_map", "pattern-only", "empty-map.yml"),
    ]
    .map(|(label, fixture, config)| {
        (
            label,
            rules_path(rule, "fixture", fixture),
            rules_path(rule, "configs", config),
        )
    })
    .to_vec();
    let root = repo_rel("test-cases/rules/postgres-json-relation-ids/fixture");
    // Patterns unset: rules and advisories stay empty even though db/fail.sql is present.
    for (label, config) in [
        ("no_options", "no-options.yml"),
        ("catalog_only", "catalog-only.yml"),
        ("map_without_pattern", "map-without-pattern.yml"),
    ] {
        cases.push((label, root.clone(), rules_path(rule, "configs", config)));
    }
    // Shared-root include/sqlInclude stand in for the unit test file list.
    // sql_not_selected must not scan src/*.ts. exclude_files drops db/fail.sql and src/query.ts.
    // include_missing and opaque_tail must not scan db/*.sql.
    for (label, config) in [
        ("sql_not_selected", "sql-not-selected.yml"),
        ("exclude_files", "exclude-files.yml"),
        ("include_missing", "include-missing.yml"),
        ("opaque_tail", "opaque-tail.yml"),
    ] {
        cases.push((label, root.clone(), rules_path(rule, "configs", config)));
    }
    assert_saved_fixture("postgres_json_relation_ids", &cases);
}

#[test]
fn postgres_json_relation_ids_runtime_table_check_json_snapshot() {
    let root = rules_path("postgres-json-relation-ids", "fixture", "runtime-tables");
    assert_saved_fixture(
        "postgres_json_relation_ids_runtime_tables",
        &[
            ("mapped", root.clone(), root.join(".no-mistakes.yml")),
            ("pattern", root.clone(), root.join("pattern.yml")),
            ("existing_baseline", root.clone(), root.join("ratchet.yml")),
        ],
    );
}

/// A query that cannot be read is an advisory with every policy but `ignore`.
#[test]
fn postgres_json_relation_ids_unread_check_json_snapshot() {
    let root = rules_path("postgres-json-relation-ids", "variants", "unread");
    let cases = [
        ("default", ".no-mistakes.yml"),
        ("fail", "report.yml"),
        ("ignore", "ignore.yml"),
        ("repository_ignore", "repository-ignore.yml"),
    ]
    .map(|(label, config)| (label, root.clone(), root.join(config)));
    assert_saved_fixture("postgres_json_relation_ids_unread", &cases);
}

/// `SET (…) = ROW(…)` writes what `SET (…) = (…)` writes.
#[test]
fn postgres_json_relation_ids_row_assignments_check_json_snapshot() {
    let rule = "postgres-json-relation-ids";
    let root = rules_path(rule, "variants", "row-assignments");
    let config = rules_path(rule, "configs", "ids.yml");
    let name = "postgres_json_relation_ids_row_assignments";
    let reports = assert_saved_fixture_report(name, &[("both", root, config)], &[], &[]);
    let advisories = reports["both"]["report"]["advisories"].as_array().unwrap();
    let lines = |file: &str| {
        let own = advisories.iter().filter(|finding| finding["file"] == file);
        own.map(|finding| finding["line"].as_u64().unwrap())
            .collect::<std::collections::BTreeSet<_>>()
    };
    assert_eq!(lines("db/plain.sql"), [1, 5].into());
    assert_eq!(lines("db/row.sql"), [1, 5, 10].into());
}
