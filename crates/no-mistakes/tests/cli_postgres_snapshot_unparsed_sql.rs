use super::check_json_snapshot::assert_saved_fixture;
use std::path::PathBuf;

/// Each rule says "could not be parsed" only for SQL that was read in full. SQL that was
/// read in part, or not at all, keeps the advice to pass SQL that can be read.
#[test]
fn postgres_unparsed_and_partly_read_sql_check_json_snapshot() {
    let root = no_mistakes::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/postgres/unparsed-and-partly-read-sql"),
    );
    let cases =
        ["max", "low"].map(|effort| (effort, root.clone(), root.join(format!("{effort}.yml"))));
    assert_saved_fixture("postgres_unparsed_and_partly_read_sql", &cases);
}
