use no_mistakes_postgres_engine::SchemaCatalog;
use no_mistakes_postgres_rules::column_requires_trigger::{
    compile_options, evaluate, Compiled, Options, RULE_ID,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
struct RuleDoc {
    rules: Vec<RuleEntry>,
}

#[derive(Deserialize)]
struct RuleEntry {
    options: serde_yaml::Value,
}

fn shared_catalog() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres/column-requires-trigger")
}

fn fixture_dir(scenario: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-column-requires-trigger/fixture")
        .join(scenario)
}

fn config_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-column-requires-trigger/configs")
        .join(format!("{name}.yml"))
}

fn compile_from_file(path: &Path) -> Compiled {
    let raw = std::fs::read_to_string(path).unwrap();
    let doc: RuleDoc = serde_yaml::from_str(&raw).unwrap();
    let options: Options = serde_yaml::from_value(doc.rules[0].options.clone()).unwrap();
    compile_options(&options).unwrap()
}

fn run_with_config(root: &Path, config: &Path) -> Vec<RuleFinding> {
    let compiled = compile_from_file(config);
    let json = std::fs::read_to_string(root.join(&compiled.schema_catalog_path)).unwrap();
    let catalog = SchemaCatalog::from_json(&json).unwrap();
    evaluate(&compiled, &catalog)
}

#[test]
fn touch_config_reports_missing_wrong_kind_column_list_and_orphan_triggers_in_order() {
    let findings = run_with_config(&shared_catalog(), &config_path("touch"));
    let targets: Vec<&str> = findings
        .iter()
        .map(|finding| {
            assert_eq!(finding.rule, RULE_ID);
            finding.target.as_deref().unwrap()
        })
        .collect();
    assert_eq!(
        targets,
        [
            "table:conditional_orders",
            "table:ghosts",
            "table:import_rows",
            "table:late_orders",
            "table:partial_orders",
            "table:statement_orders",
        ]
    );
    assert!(findings[1]
        .message
        .contains("trigger trigger_orders_touch executes fn_touch_updated_at() but the table has no updated_at column"));
    assert!(findings[4]
        .message
        .contains("only for UPDATE OF status; it must fire on every UPDATE"));
    for safe in [
        "table:orders",
        "table:invoices",
        "table:events",
        "table:order_events",
    ] {
        assert!(
            targets.iter().all(|target| *target != safe),
            "unexpected finding for {safe}: {findings:#?}"
        );
    }
}

#[test]
fn requirement_modes_shared_functions_allowlists_and_folded_names_behave_as_configured() {
    let root = shared_catalog();
    assert!(run_with_config(&root, &config_path("empty")).is_empty());

    let shared = run_with_config(&root, &config_path("shared-function"));
    assert!(shared
        .iter()
        .any(|finding| finding.target.as_deref() == Some("table:ghosts")));
    assert!(shared
        .iter()
        .any(|finding| finding.target.as_deref() == Some("table:import_rows")));
    assert!(shared
        .iter()
        .all(|finding| finding.target.as_deref() != Some("table:orders")));

    let two = run_with_config(&root, &config_path("two-requirements"));
    assert!(two.iter().any(|finding| {
        finding.target.as_deref() == Some("table:both_cols")
            && finding.message.contains("column deleted_at")
            && finding.message.contains("fn_touch_deleted_at()")
    }));

    let allow_col_list = run_with_config(&root, &config_path("allow-column-list"));
    assert!(allow_col_list
        .iter()
        .any(|finding| finding.target.as_deref() == Some("table:import_rows")));
    assert!(allow_col_list
        .iter()
        .any(|finding| finding.target.as_deref() == Some("table:ghosts")));
    assert!(allow_col_list
        .iter()
        .all(|finding| finding.target.as_deref() != Some("table:partial_orders")));

    let allow_stale = run_with_config(&root, &config_path("allow-stale"));
    assert!(allow_stale
        .iter()
        .all(|finding| finding.target.as_deref() != Some("table:import_rows")));
    assert!(allow_stale.iter().any(|finding| {
        finding.target.as_deref() == Some("table:order_events")
            && finding
                .message
                .contains("stale postgres-column-requires-trigger allow entry: table:order_events")
    }));

    let instead_of = run_with_config(&root, &config_path("instead-of"));
    assert!(instead_of.iter().any(|finding| finding
        .message
        .contains("INSTEAD OF UPDATE OR DELETE FOR EACH STATEMENT")));

    let after_insert = run_with_config(&root, &config_path("after-insert"));
    assert!(after_insert
        .iter()
        .any(|finding| finding.message.contains("AFTER INSERT FOR EACH ROW")));

    let after_truncate = run_with_config(&root, &config_path("after-truncate"));
    assert!(after_truncate.iter().any(|finding| finding
        .message
        .contains("AFTER TRUNCATE FOR EACH STATEMENT")));

    let folded = run_with_config(&root, &config_path("folded-names"));
    for expected in ["fn_touch()", "Touch()", "touch.updated()"] {
        assert!(
            folded
                .iter()
                .any(|finding| finding.message.contains(expected)),
            "missing normalized function {expected}: {folded:#?}"
        );
    }
}

#[test]
fn saved_pass_fail_and_stale_allow_fixtures_match_expected_outcomes() {
    let pass_dir = fixture_dir("pass");
    assert!(run_with_config(&pass_dir, &pass_dir.join(".no-mistakes.yml")).is_empty());

    let fail_dir = fixture_dir("fail");
    let fail = run_with_config(&fail_dir, &fail_dir.join(".no-mistakes.yml"));
    assert!(fail.iter().any(|finding| {
        finding.message.contains(
            "table has column updated_at but no BEFORE UPDATE FOR EACH ROW trigger executing fn_touch_updated_at()",
        )
    }));

    let stale_dir = fixture_dir("fail-stale-allow");
    let stale = run_with_config(&stale_dir, &stale_dir.join(".no-mistakes.yml"));
    assert!(stale.iter().any(|finding| {
        finding
            .message
            .contains("stale postgres-column-requires-trigger allow entry: table:missing")
    }));
}

#[test]
fn when_is_required_only_for_the_named_tables() {
    let root = fixture_dir("conditional");
    let findings = run_with_config(&root, &root.join(".no-mistakes.yml"));
    assert_eq!(
        findings
            .iter()
            .map(|f| f.target.as_deref().unwrap())
            .collect::<Vec<_>>(),
        [
            "table:changed",
            "table:late",
            "table:malformed",
            "table:removed",
            "table:restricted",
            "table:unconditional",
            "table:unlisted",
            "table:wrong_function",
        ]
    );
}

#[test]
fn trailing_sql_is_a_configuration_error() {
    let raw = std::fs::read_to_string(config_path("invalid-when")).unwrap();
    let doc: RuleDoc = serde_yaml::from_str(&raw).unwrap();
    let options: Options = serde_yaml::from_value(doc.rules[0].options.clone()).unwrap();
    let error = compile_options(&options).err().unwrap();
    assert!(error.to_string().contains("whenByTable.matched"));
}
