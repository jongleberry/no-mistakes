use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn coverage_producer_assertion_owner_computed_key_matches_snapshot() {
    let root = rules_path(
        "coverage-producer-assertion-owner-computed-key",
        "fixture",
        "",
    );
    assert_saved_fixture(
        "coverage_producer_assertion_owner_computed_key",
        &[(
            "computed-key-enclosing-scope",
            root.clone(),
            root.join(".no-mistakes.yml"),
        )],
    );
}
