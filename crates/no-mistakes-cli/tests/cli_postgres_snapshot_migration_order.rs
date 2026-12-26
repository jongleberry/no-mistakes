use super::check_json_snapshot::{assert_saved_fixture, rules_path};

/// Folders that mix names with and without a number, so that "3 before 264" and
/// "by name" contradict each other. `schema-folder` has more than 20 files, as
/// Rust's sort only checks the comparison on longer lists.
#[test]
fn postgres_migration_order_check_json_snapshot() {
    let folder = rules_path("postgres-column-naming", "fixture", "schema-folder");
    let three = rules_path("postgres-column-naming", "fixture", "numbered-names");
    let seeds = rules_path("postgres-idempotent-insert", "fixture", "numbered-names");
    let cases = [
        ("schema-folder", folder.clone(), ".no-mistakes.yml"),
        ("other-rules", folder, ".no-mistakes-other-rules.yml"),
        ("three-files", three, ".no-mistakes.yml"),
        ("constraint-seeds", seeds, ".no-mistakes.yml"),
    ]
    .map(|(label, root, config)| (label, root.clone(), root.join(config)));
    assert_saved_fixture("postgres_migration_order", &cases);
}
