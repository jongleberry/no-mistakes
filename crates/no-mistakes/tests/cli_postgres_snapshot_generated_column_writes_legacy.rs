use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn postgres_no_generated_column_writes_legacy_search_path_snapshot() {
    let rule = "postgres-no-generated-column-writes";
    let root = rules_path(rule, "unit-fixture", "legacy-search-path");
    let cases = ["fail", "advise", "ignore"].map(|policy| {
        (
            policy,
            root.clone(),
            rules_path(rule, "configs", &format!("legacy-search-path-{policy}.yml")),
        )
    });
    assert_saved_fixture(
        "postgres_no_generated_column_writes_legacy_search_path",
        &cases,
    );
}
