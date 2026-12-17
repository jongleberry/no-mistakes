use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_rules::polymorphic_target::{
    compile, evaluate, Compiled, Options, RULE_ID,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Deserialize)]
struct RuleDoc {
    rules: Vec<RuleEntry>,
}

#[derive(Deserialize)]
struct RuleEntry {
    message: Option<String>,
    options: serde_yaml::Value,
}

fn fixture_dir(scenario: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-polymorphic-target/fixture")
        .join(scenario)
}

fn config_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-polymorphic-target/configs")
        .join(format!("{name}.yml"))
}

fn compile_config(name: &str) -> anyhow::Result<(Options, Compiled)> {
    let raw = std::fs::read_to_string(config_path(name))?;
    let doc: RuleDoc = serde_yaml::from_str(&raw)?;
    let rule = &doc.rules[0];
    let mut raw_options = rule.options.clone();
    if raw_options["schemaCatalogPath"].is_null() {
        raw_options["schemaCatalogPath"] = "schema.json".into();
    }
    let options: Options = serde_yaml::from_value(raw_options)?;
    let compiled = compile(&options, rule.message.clone())?;
    Ok((options, compiled))
}

fn run_case(scenario: &str, config: &str) -> Vec<RuleFinding> {
    let (options, compiled) = compile_config(config).unwrap();
    let json =
        std::fs::read_to_string(fixture_dir(scenario).join(&options.schema_catalog_path)).unwrap();
    let catalog = SchemaCatalog::from_json(&json).unwrap();
    evaluate(&compiled, &catalog, &options.schema_catalog_path)
}

#[test]
fn fail_and_pass_catalogs_separate_reported_pairs_and_safe_controls_in_deterministic_order() {
    assert!(run_case("pass", "catalog").is_empty());

    let findings = run_case("fail", "catalog");
    assert_eq!(findings.len(), 6, "{findings:#?}");
    for finding in &findings {
        assert_eq!(finding.rule, RULE_ID);
        assert!(finding.line > 0, "{finding:#?}");
    }
    let summary: Vec<(&str, &str)> = findings
        .iter()
        .map(|finding| (finding.target.as_deref().unwrap(), finding.message.as_str()))
        .collect();
    for expected in [
        "table:comments: columns target_type and target_id",
        "table:bookmarks: columns item_type and item_id",
        "table:notes: columns source_type and source_id",
        "table:audit_entries: columns subject_type and subject_id",
        "table:audit_entries: columns actor_type and actor_id",
        "table:events_parent: columns ref_type and ref_id",
    ] {
        assert!(
            summary.iter().any(|(_, msg)| msg.contains(expected)),
            "missing finding `{expected}`: {summary:#?}"
        );
    }
    for unexpected in [
        "owner_id",
        "table:attachments",
        "table:reminders",
        "table:events_leaf",
        "table:custom_links",
    ] {
        assert!(
            summary.iter().all(|(_, msg)| !msg.contains(unexpected)),
            "unexpected finding `{unexpected}`: {summary:#?}"
        );
    }
    let repeat = run_case("fail", "catalog");
    assert_eq!(findings, repeat);
}

#[test]
fn allowlists_quoted_mixed_case_trailing_dot_and_stale_entries_behave_as_configured() {
    let allowed = run_case("fail", "allow");
    assert_eq!(allowed.len(), 4, "{allowed:#?}");
    assert!(allowed.iter().all(|finding| !finding
        .message
        .contains("audit_entries: columns subject_type")));
    assert!(allowed
        .iter()
        .all(|finding| !finding.message.contains("table:comments:")));

    let quoted = run_case("fail", "quoted-allow");
    assert_eq!(quoted, allowed);

    let stale = run_case("fail", "stale-allow");
    assert_eq!(stale.len(), 7, "{stale:#?}");
    assert!(stale.iter().any(|finding| {
        finding.target.as_deref() == Some("column:bookmarks.owner_id")
            && finding.message.contains(
                "stale postgres-polymorphic-target allow entry: column:bookmarks.owner_id",
            )
    }));

    assert_eq!(run_case("mixed-case", "catalog").len(), 3);
    let mixed_allow = run_case("mixed-case", "mixed-case-allow");
    assert_eq!(mixed_allow.len(), 2, "{mixed_allow:#?}");
    assert!(mixed_allow
        .iter()
        .any(|finding| finding.target.as_deref() == Some("table:plain")));
    assert!(mixed_allow.iter().any(|finding| {
        finding
            .message
            .contains("stale postgres-polymorphic-target allow entry: column:Orders.ref_id")
    }));

    let trailing = run_case("trailing-dot", "trailing-dot");
    assert!(trailing.is_empty(), "{trailing:#?}");
}

#[test]
fn custom_suffix_and_custom_message_apply_without_changing_other_controls() {
    let custom_suffix = run_case("fail", "custom-suffix");
    assert_eq!(custom_suffix.len(), 1, "{custom_suffix:#?}");
    assert_eq!(
        custom_suffix[0].target.as_deref(),
        Some("table:custom_links")
    );
    assert!(custom_suffix[0]
        .message
        .contains("columns target_kind and target_ref"));

    let custom_message = run_case("fail", "custom-message");
    assert_eq!(custom_message.len(), 6, "{custom_message:#?}");
    assert!(custom_message.iter().all(|finding| {
        finding
            .message
            .contains("replace polymorphic target with explicit nullable foreign keys")
    }));
}
