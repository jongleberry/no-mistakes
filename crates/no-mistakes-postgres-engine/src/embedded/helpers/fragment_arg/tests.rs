use crate::embedded::{extract_embedded_sql_from_source, EmbeddedSqlOptions};
use std::cell::Cell;
use std::path::PathBuf;

thread_local! {
    static COPIES: Cell<Option<usize>> = const { Cell::new(None) };
}

fn count_clone() {
    if let Some(count) = COPIES.get() {
        // Stop at the bound so a regression cannot exhaust memory in CI.
        assert!(count < 4 * 31, "shared SQL fragment copied once per path");
        COPIES.set(Some(count + 1));
    }
}

#[test]
fn shared_object_dag_bounds_fragment_copies() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
        "../../fixtures/performance/annotation-shared-record-dag/shared-object-dag-30/root.mts",
    );
    let source = std::fs::read_to_string(&path).unwrap();
    COPIES.set(Some(0));
    let facts = extract_embedded_sql_from_source(
        &path,
        &source,
        &EmbeddedSqlOptions::configured("@data-stores/psql", &[]),
    );
    let copies = COPIES.replace(None).unwrap();
    assert_eq!(copies, 0, "referencing a holder should share its contents");
    assert_eq!(
        facts.calls[0].sql_text.as_deref(),
        Some("/* probe */ SELECT 1")
    );
}

impl Clone for super::FragmentArg {
    fn clone(&self) -> Self {
        count_clone();
        Self(self.0.clone())
    }
}
