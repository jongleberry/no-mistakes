use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn postgres_indexed_predicates_snapshot() {
    let rule = "postgres-indexed-predicates";
    let cases = [
        "stage1", "stage2", "stage3", "cases", "review", "catalog", "missing", "empty", "unknown",
    ]
    .map(|case| {
        let dir = if case.starts_with("stage") || matches!(case, "missing" | "empty" | "unknown") {
            "stages"
        } else {
            case
        };
        (
            case,
            rules_path(rule, "fixture", dir),
            rules_path(rule, "configs", &format!("{case}.yml")),
        )
    });
    assert_saved_fixture("postgres_indexed_predicates", &cases);
}
