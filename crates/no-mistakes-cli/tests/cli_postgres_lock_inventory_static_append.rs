use super::*;

#[test]
fn bound_inserts_on_transaction_query_members() {
    let root = fixture("bound-inserts");
    assert_marked(&root, ".no-mistakes.yml", &["src/record.mts"]);
    assert_saved_fixture(
        "postgres_lock_inventory_bound_inserts",
        &[("bound-inserts", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn static_append_requires_a_closed_fragment() {
    let root = fixture("static-append");
    assert_marked(
        &root,
        ".no-mistakes.yml",
        &["src/use.mts", "src/parts.mts", "src/unsafe.mts"],
    );
    assert_saved_fixture(
        "postgres_lock_inventory_static_append",
        &[("static-append", root.clone(), root.join(".no-mistakes.yml"))],
    );
}
