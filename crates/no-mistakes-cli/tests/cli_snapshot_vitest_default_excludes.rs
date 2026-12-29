use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn vitest_default_excludes_json_matches_snapshot() {
    let root = rules_path("vitest-default-excludes", "fixture", "report");
    let factories = rules_path("vitest-default-excludes", "fixture", "factories");
    let overlap = rules_path("vitest-default-excludes", "fixture", "overlap");
    let literal_controls = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/rules/vitest-default-excludes");
    assert_saved_fixture(
        "vitest_default_excludes",
        &[
            ("report", root.clone(), root.join(".no-mistakes.yml")),
            (
                "factories",
                factories.clone(),
                factories.join(".no-mistakes.yml"),
            ),
            ("overlap", overlap.clone(), overlap.join(".no-mistakes.yml")),
            (
                "literal-controls",
                literal_controls.clone(),
                literal_controls.join(".no-mistakes.yml"),
            ),
            (
                "custom",
                literal_controls.clone(),
                literal_controls.join("custom.yml"),
            ),
        ],
    );
}

#[test]
fn vitest_default_excludes_spreads_check_json_snapshot() {
    let root = rules_path("vitest-default-excludes", "fixture", "spreads");
    assert_saved_fixture(
        "vitest_default_excludes_spreads",
        &[
            ("spreads", root.clone(), root.join(".no-mistakes.yml")),
            ("satisfied", root.clone(), root.join("satisfied.yml")),
        ],
    );
}

#[test]
fn vitest_default_excludes_later_spread_snapshot() {
    let root = rules_path("vitest-default-excludes", "fixture", "later-spread");
    assert_saved_fixture(
        "vitest_default_excludes_later_spread",
        &[
            ("reproduction", root.clone(), root.join(".no-mistakes.yml")),
            ("order", root.clone(), root.join("order.yml")),
            ("config", root.clone(), root.join("config.yml")),
        ],
    );
}

#[test]
fn vitest_default_excludes_project_spreads_snapshot() {
    let root = rules_path("vitest-default-excludes", "fixture", "review");
    assert_saved_fixture(
        "vitest_default_excludes_project_spreads",
        &[
            ("projects", root.clone(), root.join(".no-mistakes.yml")),
            ("callbacks", root.clone(), root.join("callbacks.yml")),
            ("config-only", root.clone(), root.join("single.yml")),
            ("overlap", root.clone(), root.join("overlap.yml")),
            ("imported-var", root.clone(), root.join("enforced.yml")),
        ],
    );
}
