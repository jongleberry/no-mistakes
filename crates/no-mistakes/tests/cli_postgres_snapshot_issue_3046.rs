use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn postgres_namespace_issue_3046_check_json_snapshot() {
    let rule = "postgres-no-offset";
    let cases: Vec<_> = [
        ("repro", "issue-3046.yml"),
        ("import-type", "issue-3046.yml"),
        ("type-shadow", "issue-3046.yml"),
        ("recall", "issue-3046-executors.yml"),
        ("builder-mutations", "issue-3046-builders.yml"),
        ("nested", "issue-3046.yml"),
        ("declare", "issue-3046.yml"),
        ("scope-isolation", "issue-3046-executors.yml"),
    ]
    .into_iter()
    .map(|(label, config)| {
        (
            label,
            rules_path(rule, "fixture", &format!("issue-3046/{label}")),
            rules_path(rule, "configs", config),
        )
    })
    .collect();
    assert_saved_fixture("postgres_namespace_issue_3046", &cases);
}

#[test]
fn postgres_executor_syntax_check_json_snapshot() {
    let rule = "postgres-no-offset";
    let root = rules_path(rule, "fixture", "executor-syntax");
    let config = rules_path(rule, "configs", "executor-syntax.yml");
    let annotations = rules_path(rule, "configs", "executor-annotations.yml");
    let global = rules_path(rule, "configs", "global-tag.yml");
    assert_saved_fixture(
        "postgres_executor_syntax",
        &[
            ("executors", root.clone(), config),
            ("global", root.clone(), global),
            ("annotations", root, annotations),
        ],
    );
}

#[test]
fn postgres_held_executor_syntax_check_json_snapshot() {
    let root = rules_path(
        "postgres-held-client-imported-calls",
        "fixture",
        "executor-syntax",
    );
    let config = root.join(".no-mistakes.yml");
    assert_saved_fixture(
        "postgres_held_executor_syntax",
        &[("executors", root, config)],
    );
}
