use super::*;
use std::collections::BTreeSet;

#[test]
fn explicit_search_path_keeps_bare_base_table_name() {
    let mut columns = ColumnIndex::default();
    columns
        .columns
        .insert("orders".into(), BTreeSet::from(["id".into()]));
    let search_path = SqlCreationNamespace::Ordered(vec!["audit".into()]);
    let resolved = resolve("orders", &columns, None, Some(&search_path));
    assert_eq!(
        resolved.map(|(key, _)| key.into_owned()).as_deref(),
        Some("orders")
    );
}

#[test]
fn unresolved_search_path_rejects_unqualified_lookup_but_keeps_qualified() {
    let mut columns = ColumnIndex::default();
    columns
        .columns
        .insert("items".into(), BTreeSet::from(["id".into()]));
    columns
        .columns
        .insert("pg_temp.items".into(), BTreeSet::from(["id".into()]));
    let unresolved = SqlCreationNamespace::Unresolved;
    assert!(resolve("items", &columns, None, Some(&unresolved)).is_none());
    assert_eq!(
        resolve("pg_temp.items", &columns, None, Some(&unresolved))
            .map(|(key, _)| key.into_owned())
            .as_deref(),
        Some("pg_temp.items")
    );
}
