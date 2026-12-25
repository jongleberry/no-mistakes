use super::check_json_snapshot;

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
            "required_predicates_catalog",
            "postgres-required-predicates",
            "skipped-forms",
            "catalog.yml",
        ),
        (
            "query_annotation",
            "postgres-require-query-annotation",
            "batch-annotations",
            ".no-mistakes.yml",
        ),
    ]
    .map(|(label, rule, fixture, config)| {
        let root = check_json_snapshot::rules_path(rule, "fixture", fixture);
        let config = root.join(config);
        (label, root, config)
    });
    let mut cases = cases.to_vec();
    let rule = "postgres-duplicate-function-body";
    cases.push((
        "duplicate_function_body",
        check_json_snapshot::rules_path(rule, "fixture", "name-positions"),
        check_json_snapshot::rules_path(rule, "configs", "catalog.yml"),
    ));
    check_json_snapshot::assert_saved_fixture("postgres_skipped_forms", &cases);
}
