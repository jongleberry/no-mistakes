use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn grouping_parameters_check_json_snapshot() {
    let fixture = |name| rules_path("postgres-no-offset", "fixture", name);
    let grouped = fixture("grouping-parameters");
    let sibling = fixture("grouping-siblings");
    let alone = fixture("offset-alone");
    assert_saved_fixture(
        "postgres_grouping_parameters",
        &[
            ("sibling", sibling.clone(), sibling.join(".no-mistakes.yml")),
            ("alone", alone.clone(), alone.join(".no-mistakes.yml")),
            ("fail", grouped.clone(), grouped.join(".no-mistakes.yml")),
            (
                "ignore",
                grouped.clone(),
                grouped.join(".no-mistakes-ignore.yml"),
            ),
        ],
    );
}
