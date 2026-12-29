use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn postgres_fragment_members() {
    let locks = rules_path("postgres-lock-inventory", "fixture", "member-exports");
    let tags = rules_path(
        "postgres-sql-fragment-escape",
        "fixtures",
        "destructured-tag",
    );
    assert_saved_fixture(
        "postgres_fragment_members",
        &[
            ("locks", locks.clone(), locks.join("check.yml")),
            ("tags", tags.clone(), tags.join("check.yml")),
        ],
    );
}
