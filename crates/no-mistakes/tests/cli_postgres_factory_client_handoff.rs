use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn literal_queries_after_factory_client_handoff() {
    let root = rules_path(
        "postgres-no-test-state-mutation",
        "factory-client-handoff",
        "",
    );
    let config = root.join("config.yml");
    assert_saved_fixture("postgres_factory_client_handoff", &[("max", root, config)]);
}
