use super::super::check_json_snapshot;

#[test]
fn postgres_group_a_checks_known_keys_with_partial_index_or_column_evidence() {
    let root = check_json_snapshot::rules_path(
        "postgres-key-column-types",
        "fixture",
        "migration-index-coverage",
    );
    let reports = check_json_snapshot::assert_saved_fixture_report(
        "postgres_group_a_key_evidence",
        &[
            ("foreign", root.clone(), root.join("foreign.yml")),
            ("primary", root.clone(), root.join("primary.yml")),
        ],
        &[],
        &[],
    );
    for (case, target, line) in [
        ("foreign", "constraint:child.child_parent_fk", 4),
        ("primary", "constraint:archive.archive_pkey", 2),
    ] {
        let result = &reports[case];
        assert_eq!(result["exitCode"], 1);
        let rules = result["report"]["rules"].as_array().unwrap();
        assert_eq!(rules.len(), 1, "{rules:?}");
        assert_eq!(rules[0]["target"], target);
        assert_eq!(rules[0]["line"], line);
    }
}

#[test]
fn postgres_group_a_keeps_imported_column_inventory_unknown_when_omitted() {
    let root = check_json_snapshot::rules_path(
        "postgres-table-shape",
        "fixture",
        "migration-imported-columns",
    );
    let reports = check_json_snapshot::assert_saved_fixture_report(
        "postgres_group_a_imported_columns",
        &[
            ("imported", root.clone(), root.join(".no-mistakes.yml")),
            ("unmatched", root.clone(), root.join("unmatched.yml")),
        ],
        &[],
        &[],
    );
    let report = &reports["imported"]["report"];
    let rules = report["rules"].as_array().unwrap();
    assert_eq!(rules.len(), 4, "{rules:?}");
    for target in [
        "table:t",
        "trigger:tbl_entries.audit",
        "constraint:tbl_entries.tbl_entries_pkey",
        "constraint:tbl_entries.tbl_entries_parent_id_fkey",
    ] {
        assert!(
            rules.iter().any(|finding| finding["target"] == target
                && finding["file"] == "schema.sql"
                && finding["line"] == 9),
            "{rules:?}"
        );
    }
    assert!(report["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .any(|warning| {
            warning
                .as_str()
                .unwrap()
                .contains("postgres-table-shape skipped checks")
        }));
    let report = &reports["unmatched"]["report"];
    assert!(report["rules"].as_array().unwrap().is_empty(), "{report}");
    assert!(report["warnings"][0]
        .as_str()
        .unwrap()
        .contains("matched no migration files"));
}
