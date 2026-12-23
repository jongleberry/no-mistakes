use super::check_json_snapshot::{assert_saved_fixture, rules_path};

#[test]
fn postgres_skipped_forms_check_json_snapshot() {
    // Each fixture holds the skipped forms beside the spellings that must stay clean.
    let cases = [
        (
            "required_predicates",
            "postgres-required-predicates",
            "skipped-forms",
            ".no-mistakes.yml",
        ),
        (
            "lock_inventory",
            "postgres-lock-inventory",
            "opened-transaction-gaps",
            ".no-mistakes.yml",
        ),
        (
            "held_client",
            "postgres-held-client-imported-calls",
            "rust-method-bodies",
            ".no-mistakes.yml",
        ),
        (
            "query_annotation",
            "postgres-require-query-annotation",
            "batch-annotations",
            ".no-mistakes.yml",
        ),
    ]
    .map(|(label, rule, fixture, config)| {
        let root = rules_path(rule, "fixture", fixture);
        let config = root.join(config);
        (label, root, config)
    });
    let mut cases = cases.to_vec();
    let rule = "postgres-duplicate-function-body";
    cases.push((
        "duplicate_function_body",
        rules_path(rule, "fixture", "name-positions"),
        rules_path(rule, "configs", "catalog.yml"),
    ));
    assert_saved_fixture("postgres_skipped_forms", &cases);
}
