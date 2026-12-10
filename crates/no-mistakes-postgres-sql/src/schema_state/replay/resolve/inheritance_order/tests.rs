use super::{inheritance_children, SchemaState};
use std::cell::Cell;

thread_local! { pub(super) static SCANS: Cell<usize> = const { Cell::new(0) }; }

#[test]
fn server_cascade_indexes_relation_edges_once_for_multiple_roots() {
    let sql = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/postgres/schema-supplement/foreign-partition/server-cascade-batch.sql"
    ));
    let facts = crate::extract_migration_facts(sql);
    SCANS.set(0);
    let state = SchemaState::from_named_files(&[("server-cascade-batch.sql", &facts)]);

    assert_eq!(SCANS.get(), 1);
    for removed in ["events_archive", "events_older", "archived_events"] {
        assert!(state.relation("public", removed).is_none(), "{removed}");
    }
    let children = inheritance_children(&state, true);
    let retained_children = &children[&("public".to_owned(), "events".to_owned())];
    assert_eq!(retained_children.len(), 2);
    for retained in ["events_default", "events_recent"] {
        assert!(state.relation("public", retained).is_some(), "{retained}");
    }
}
