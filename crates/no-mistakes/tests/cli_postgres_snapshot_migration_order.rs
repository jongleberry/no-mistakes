use super::check_json_snapshot::{assert_saved_fixture, rules_path};

/// One file per table, some with a number in the name. More than 20 files, as
/// Rust's sort only checks the comparison on longer lists.
#[test]
fn postgres_migration_order_check_json_snapshot() {
    let root = rules_path("postgres-column-naming", "fixture", "schema-folder");
    assert_saved_fixture(
        "postgres_migration_order",
        &[("schema-folder", root.clone(), root.join(".no-mistakes.yml"))],
    );
}
