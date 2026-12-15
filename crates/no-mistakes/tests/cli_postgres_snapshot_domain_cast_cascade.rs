use super::check_json_snapshot::{assert_saved_fixture, rules_path};

const RULE: &str = "postgres-column-check-constraints";

#[test]
fn postgres_column_check_constraints_domain_cast_cascade_check_json_snapshot() {
    let fixture = rules_path(RULE, "fixture", "domain-cast-cascade");
    let config = fixture.join(".no-mistakes.yml");
    let shadowing = rules_path(RULE, "fixture", "domain-cast-shadowing");
    let shadowing_config = shadowing.join(".no-mistakes.yml");
    let fresh = rules_path(RULE, "fixture", "domain-cast-fresh-schema");
    let fresh_config = fresh.join(".no-mistakes.yml");
    let safe = rules_path(RULE, "fixture", "domain-cast-safe-check");
    let safe_config = safe.join(".no-mistakes.yml");
    assert_saved_fixture(
        "postgres_column_check_constraints_domain_cast_cascade",
        &[
            ("routine_drop", fixture, config),
            ("partial_migrations", shadowing, shadowing_config),
            ("fresh_schema", fresh, fresh_config),
            ("safe_check", safe, safe_config),
        ],
    );
}

#[test]
fn postgres_uncertain_cascades_check_json_snapshot() {
    let cases = [
        (
            "operator",
            "postgres-materialized-view-shape",
            "operator-cascade",
        ),
        (
            "distinct",
            "postgres-materialized-view-shape",
            "distinct-cascade",
        ),
        ("array", "postgres-required-comments", "array-cascade"),
        ("validation", RULE, "deferred-cascade"),
        ("rebind", RULE, "operator-rebind"),
    ]
    .map(|(label, rule, name)| {
        let root = rules_path(rule, "fixture", name);
        let config = root.join(".no-mistakes.yml");
        (label, root, config)
    });
    assert_saved_fixture("postgres_uncertain_cascades", &cases);
}
