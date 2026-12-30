use crate::{codebase, config};
use codebase::rules::markdown_mermaid_validation::check_with_files;
use no_mistakes_register_quality::markdown::mermaid_validation::{
    check_with_files_and_facts, fact_candidate_files,
};
use no_mistakes_rules_quality::markdown_facts::{MarkdownFactMap, MarkdownFactPlan};
use std::path::PathBuf;

#[test]
fn fact_preparation_uses_the_union_of_filtered_rule_targets() {
    let root =
        codebase::ts_resolver::normalize_path(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
            "../../crates/no-mistakes-rules-quality/fixtures/rules/markdown-mermaid-validation",
        ));
    let mut config =
        config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    config.rules[0].include = vec!["invalid-uppercase.MD".to_string()];
    let mut second = config.rules[0].clone();
    second.include = vec!["*.mdx".to_string(), "*.MdX".to_string()];
    second.exclude = vec!["jsx-adjacent-invalid.mdx".to_string()];
    config.rules.push(second);
    let files = [
        "invalid-state.md",
        "invalid-uppercase.MD",
        "invalid-mixed.MdX",
        "jsx-adjacent-invalid.mdx",
        "valid.md",
    ]
    .map(|name| root.join(name));

    let targets = fact_candidate_files(&root, &config, &files).unwrap();
    assert_eq!(
        targets,
        vec![
            root.join("invalid-mixed.MdX"),
            root.join("invalid-uppercase.MD"),
        ]
    );

    let sources = codebase::rules::source_store_for_files(&files);
    let mut plan = MarkdownFactPlan::default();
    plan.request_pulldown(targets);
    let _facts = MarkdownFactMap::prepare(&plan, &sources);
    assert_eq!(sources.physical_read_count(), 2);
}

#[test]
fn standalone_mermaid_validation_matches_prepared_facts_for_saved_documents() {
    let root =
        codebase::ts_resolver::normalize_path(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
            "../../crates/no-mistakes-rules-quality/fixtures/rules/markdown-mermaid-validation",
        ));
    let config = config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    let files = [
        "invalid-state.md",
        "invalid-uppercase.MD",
        "valid.md",
        "excluded.md",
    ]
    .map(|name| root.join(name));
    let standalone = check_with_files(&root, &config, &files).unwrap();
    assert_eq!(standalone.len(), 2);
    assert_eq!(
        standalone
            .iter()
            .map(|finding| finding.file.as_str())
            .collect::<Vec<_>>(),
        ["invalid-state.md", "invalid-uppercase.MD"]
    );
    assert!(standalone
        .iter()
        .all(|finding| finding.message.contains("invalid Mermaid diagram")));
    let sources = codebase::rules::source_store_for_files(&files);
    let mut plan = MarkdownFactPlan::default();
    plan.request_pulldown(fact_candidate_files(&root, &config, &files).unwrap());
    let facts = MarkdownFactMap::prepare(&plan, &sources);
    let prepared = check_with_files_and_facts(&root, &config, &files, &facts).unwrap();
    assert_eq!(
        serde_json::to_value(standalone).unwrap(),
        serde_json::to_value(prepared).unwrap()
    );
    assert_eq!(sources.physical_read_count(), 3);
}

#[test]
fn standalone_mermaid_validation_surfaces_missing_source_instead_of_partial_results() {
    let root =
        codebase::ts_resolver::normalize_path(&PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(
            "../../crates/no-mistakes-rules-quality/fixtures/rules/markdown-mermaid-validation",
        ));
    let config = config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
    let missing = root.join("not-present.md");
    assert!(!missing.exists());
    let error =
        check_with_files(&root, &config, &[root.join("invalid-state.md"), missing]).unwrap_err();
    assert!(format!("{error:#}").contains("not-present.md"), "{error:#}");
}
