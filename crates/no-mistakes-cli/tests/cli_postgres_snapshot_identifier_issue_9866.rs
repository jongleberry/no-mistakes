use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn identifier_helper_returns_snapshot() {
    let root = rules_path(
        "postgres-no-unbounded-sql-identifier",
        "fixture",
        "helper-returns",
    );
    let cases = ["check", "report", "ignore"]
        .map(|name| (name, root.clone(), root.join(format!("{name}.yml"))));
    assert_saved_fixture("postgres_identifier_helper_returns", &cases);
}

#[test]
fn identifier_helper_returns_controls() {
    let root = rules_path(
        "postgres-no-unbounded-sql-identifier",
        "fixture",
        "helper-controls",
    );
    assert_saved_fixture(
        "postgres_identifier_helper_controls",
        &[("controls", root.clone(), root.join("check.yml"))],
    );
}

#[test]
fn identifier_helper_returns_closed_names() {
    let root = rules_path(
        "postgres-no-unbounded-sql-identifier",
        "fixture",
        "helper-closed-returns",
    );
    assert_saved_fixture(
        "postgres_identifier_closed_returns",
        &[("closed", root.clone(), root.join("check.yml"))],
    );
}

#[test]
fn identifier_helper_returns_provenance() {
    let root = rules_path(
        "postgres-no-unbounded-sql-identifier",
        "fixture",
        "helper-provenance",
    );
    let cases =
        ["check", "ignore"].map(|name| (name, root.clone(), root.join(format!("{name}.yml"))));
    assert_saved_fixture("postgres_identifier_helper_provenance", &cases);
}
