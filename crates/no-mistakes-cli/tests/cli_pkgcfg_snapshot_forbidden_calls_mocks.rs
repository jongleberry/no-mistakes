use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn forbidden_calls_mocked_owner_json_matches_snapshot() {
    let root = rules_path("forbidden-calls", "mocked-owner", "fixture");
    assert_saved_fixture(
        "forbidden_calls_mocked_owner",
        &[("mocked_owner", root.clone(), root.join(".no-mistakes.yml"))],
    );
}

#[test]
fn forbidden_calls_mocked_factory_json_matches_snapshot() {
    let root = rules_path("forbidden-calls", "mocked-factory", "fixture");
    assert_saved_fixture(
        "forbidden_calls_mocked_factory",
        &[
            ("mocked", root.clone(), root.join(".no-mistakes.yml")),
            ("destructured", root.clone(), root.join("destructured.yml")),
            ("member", root.clone(), root.join("member.yml")),
            (
                "import_options",
                root.clone(),
                root.join("import-options.yml"),
            ),
            (
                "hoisted_callback",
                root.clone(),
                root.join("hoisted-callback.yml"),
            ),
            (
                "inline_callback",
                root.clone(),
                root.join("inline-callback.yml"),
            ),
            ("no_mock", root.clone(), root.join("fail-no-mock.yml")),
            (
                "other_module",
                root.clone(),
                root.join("fail-other-module.yml"),
            ),
            ("impure", root.clone(), root.join("fail-impure.yml")),
            ("hoisted", root.clone(), root.join("fail-hoisted.yml")),
        ],
    );
}
