use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn postgres_conditional_execute() {
    let root = rules_path("postgres-fk-index", "fixture", "conditional-execute");
    assert_saved_fixture(
        "postgres_conditional_execute",
        &[("execute", root.clone(), root.join("check.yml"))],
    );
}
