use super::{assert_saved_fixture, rules_path};

#[test]
fn postgres_relation_replay_check_json_snapshot() {
    let root =
        rules_path("postgres-sql-shape-policy", "fixture", "session-evidence").join("resets");
    let mut cases = [
        "off-path-vacancy",
        "incomplete-move",
        "bare-vacancy",
        "live-first",
        "off-path",
        "on-path",
        "materialized",
        "materialized-reset",
    ]
    .map(|name| (name, root.clone(), root.join(format!("{name}.yml"))))
    .to_vec();
    let rule = "postgres-no-generated-column-writes";
    cases.push((
        "guarded-placement",
        rules_path(rule, "unit-fixture", "guarded-placement"),
        rules_path(rule, "configs", "missing-fail.yml"),
    ));
    assert_saved_fixture("postgres_relation_replay", &cases);
}
