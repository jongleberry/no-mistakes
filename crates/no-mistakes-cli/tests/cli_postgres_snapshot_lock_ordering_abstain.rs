use super::check_json_snapshot::{assert_saved_fixture_report, rules_path};

#[test]
fn postgres_lock_ordering_abstain_check_json_snapshot() {
    let rule = "postgres-lock-ordering";
    let reports = assert_saved_fixture_report(
        "postgres_lock_ordering_abstain",
        &[
            (
                "closed_table_identifier",
                rules_path(rule, "fixture", "closed-table-identifier"),
                rules_path(rule, "configs", "catalog.yml"),
            ),
            (
                "appended_scope_fragment",
                rules_path(rule, "fixture", "appended-scope-fragment"),
                rules_path(rule, "configs", "ignore-unanalyzable.yml"),
            ),
        ],
        &[],
        &[],
    );
    let findings = reports["appended_scope_fragment"]["report"]["rules"]
        .as_array()
        .unwrap();
    assert_eq!(findings.len(), 1, "{reports}");
    assert_eq!(findings[0]["file"], "src/violation.ts");
    assert_eq!(findings[0]["target"], "lock-ordering");
}

#[test]
fn imported_filter_find_check_json_snapshot() {
    let rule = "postgres-lock-ordering";
    assert_saved_fixture_report(
        "postgres_imported_filter_find",
        &[(
            "filtered",
            rules_path(rule, "fixture", "imported-filter-find"),
            rules_path(rule, "configs", "default.yml"),
        )],
        &[],
        &["--include-sql-verdicts"],
    );
}

#[test]
fn export_find_check_json_snapshot() {
    let rule = "postgres-lock-ordering";
    let cases = [
        "export-find",
        "export-find-each",
        "export-find-shadow",
        "export-find-write",
        "export-find-other",
        "export-find-unknown",
        "export-find-replaced",
        "export-find-rows",
        "export-find-nested",
    ];
    assert_saved_fixture_report(
        "postgres_export_find",
        &cases.map(|name| {
            (
                name,
                rules_path(rule, "fixture", name),
                rules_path(rule, "configs", "export-find.yml"),
            )
        }),
        &[],
        &["--include-sql-verdicts"],
    );
}

/// Every form in `violation.ts` is reported, and none of its ordered twins.
#[test]
fn write_subqueries_check_json_snapshot() {
    let rule = "postgres-lock-ordering";
    let root = rules_path(rule, "fixture", "write-subqueries");
    let reports = assert_saved_fixture_report(
        "postgres_lock_ordering_write_subqueries",
        &[
            (
                "without_catalog",
                root.clone(),
                rules_path(rule, "configs", "default.yml"),
            ),
            (
                "with_catalog",
                root.clone(),
                rules_path(rule, "configs", "catalog.yml"),
            ),
        ],
        &[],
        &["--include-sql-verdicts"],
    );
    let count = |case: &str, file: &str| {
        reports[case]["report"]["rules"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|finding| finding["file"] == file)
            .count()
    };
    for case in ["without_catalog", "with_catalog"] {
        assert_eq!(count(case, "src/violation.ts"), 12, "{case}");
        assert_eq!(count(case, "src/ordered.ts"), 0, "{case}");
        assert_eq!(count(case, "src/unresolved.ts"), 0, "{case}");
        assert_eq!(count(case, "src/catalog.ts"), 1, "{case}");
    }
}
