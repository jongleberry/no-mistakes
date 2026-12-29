use super::super::check_with_files_sources_and_facts;
use super::{check_with_files, fixture_root};

#[test]
fn region_scan_rejects_a_column_bound_that_is_not_table_column() {
    let root = fixture_root();
    let files = [root.join("schema.json"), root.join("sql/valid.sql")];
    let yaml = std::fs::read_to_string(root.join("column-bound-regions/scan-orders.yml")).unwrap();
    let error = check_with_files(&root, &super::config(&yaml), &files).unwrap_err();
    assert!(
        error.to_string().contains("must name table.column"),
        "{error}"
    );
}

#[test]
fn programmatic_column_bound_advice_keeps_application_identity() {
    let root = fixture_root().join("column-proof");
    let config: no_mistakes_core::config::v2::NoMistakesConfig = serde_yaml::from_str(
        &std::fs::read_to_string(root.join("advisory-applications.yml")).unwrap(),
    )
    .unwrap();
    let files = vec![root.join("schema.json")];
    let sources = no_mistakes_core::codebase::rules::source_store_for_files(&files);
    let facts = no_mistakes_core::codebase::postgres::prepare_rule_sql_facts(
        &root,
        &files,
        sources.clone(),
        &config,
        &[super::RULE_ID],
    )
    .unwrap();
    check_with_files_sources_and_facts(&root, &config, &files, &sources, &facts).unwrap();

    let advisories: Vec<_> = facts
        .sql_verdicts()
        .into_iter()
        .filter(|verdict| verdict.subcheck == "column-bounds-evidence")
        .collect();
    let applications: Vec<_> = advisories
        .iter()
        .map(|verdict| {
            let application = verdict
                .application
                .as_ref()
                .expect("advice belongs to its application");
            (
                application.index,
                application.name.as_deref(),
                &verdict.file,
                verdict.span,
            )
        })
        .collect();
    let [(first_index, first_name, first_file, first_span), (second_index, second_name, second_file, second_span)] =
        applications.as_slice()
    else {
        panic!("expected two column bound advisories")
    };
    assert_eq!((*first_index, *first_name), (0, Some("queue-bounds")));
    assert_eq!((*second_index, *second_name), (1, Some("account-bounds")));
    assert_eq!(first_file, second_file);
    assert_eq!(first_span, second_span);
}
