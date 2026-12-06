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
