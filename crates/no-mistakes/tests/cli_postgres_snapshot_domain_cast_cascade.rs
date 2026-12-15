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
    const VIEW: &str = "postgres-materialized-view-shape";
    const DEFAULT: &str = ".no-mistakes.yml";
    let cases = [
        ("operator", VIEW, "operator-cascade", DEFAULT),
        ("distinct", VIEW, "distinct-cascade", DEFAULT),
        ("predicates", VIEW, "predicate-cascade", DEFAULT),
        ("advise", VIEW, "distinct-cascade", "advise.yml"),
        ("ignore", VIEW, "distinct-cascade", "ignore.yml"),
        (
            "array",
            "postgres-required-comments",
            "array-cascade",
            DEFAULT,
        ),
        ("validation", RULE, "deferred-cascade", DEFAULT),
        ("rebind", RULE, "operator-rebind", DEFAULT),
    ]
    .map(|(label, rule, name, config)| {
        let root = rules_path(rule, "fixture", name);
        let config = root.join(config);
        (label, root, config)
    });
    assert_saved_fixture("postgres_uncertain_cascades", &cases);
}
