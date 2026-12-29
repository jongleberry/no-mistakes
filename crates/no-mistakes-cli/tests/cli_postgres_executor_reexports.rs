use super::check_json_snapshot::assert_saved_fixture;
use std::path::PathBuf;

#[test]
fn postgres_executor_reexports_check_json_snapshot() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/postgres/executor-reexports"),
    );
    assert_saved_fixture(
        "postgres_executor_reexports",
        &["checks", "low", "max", "offset"]
            .map(|name| (name, root.clone(), root.join(format!("{name}.yml")))),
    );
}
