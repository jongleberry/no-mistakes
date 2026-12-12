use super::SchemaState;
use std::cell::Cell;

thread_local! { pub(super) static SCANS: Cell<usize> = const { Cell::new(0) }; }

#[test]
fn foreign_partition_index_attachments_share_one_coverage_scan_during_replay() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/index-attachment-work.sql"
    ));
    let facts = crate::extract_migration_facts(sql);
    SCANS.set(0);
    let state = SchemaState::from_named_files(&[("index-attachment-work.sql", &facts)]);
    assert_eq!(
        SCANS.get(),
        2,
        "one scan for replay and one for final coverage"
    );
    for (table, name) in [
        ("events", "events_idx"),
        ("audit", "audit_idx"),
        ("audit_branch", "audit_branch_idx"),
    ] {
        let relation = state.relation("public", table).unwrap();
        assert!(!relation.indexes[name].needs_explicit_validation, "{name}");
        assert!(relation.coverage.indexes.is_proven(), "{table}");
    }
    for table in [
        "events_first",
        "events_second",
        "events_third",
        "events_fourth",
    ] {
        let relation = state.relation("public", table).unwrap();
        let index = &relation.indexes[&format!("{table}_idx")];
        assert_eq!(index.partition_of.as_ref().unwrap().2, "events_idx");
    }
    for table in ["archive", "archive_branch"] {
        assert!(!state
            .relation("public", table)
            .unwrap()
            .coverage
            .indexes
            .is_proven());
    }
    let archive = state.relation("public", "archive").unwrap();
    let crate::schema_state::CategoryCoverage::Unknown { line, .. } = &archive.coverage.indexes
    else {
        panic!("expected incomplete index coverage for archive");
    };
    assert_eq!(*line, archive.indexes["archive_other_idx"].provenance.line);
}

#[test]
fn foreign_partition_rejects_explicit_indexes_but_local_indexes_attach() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/foreign-index.sql"
    ));
    let facts = crate::extract_migration_facts(sql);
    let state = SchemaState::from_named_files(&[("foreign-index.sql", &facts)]);
    let remote = state.relation("public", "items_remote").unwrap();
    assert!(remote.indexes.is_empty());
    let local = state.relation("public", "items_local").unwrap();
    assert_eq!(
        local.indexes["local_idx"].partition_of,
        Some(("public".into(), "items".into(), "items_idx".into()))
    );
}
