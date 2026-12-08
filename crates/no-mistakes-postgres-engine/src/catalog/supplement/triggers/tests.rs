use super::super::supplement_from_file;
use super::super::tests::fixture_root;
use crate::catalog::trigger::parse_trigger;
use crate::{test_support::FsSources, SchemaState};
use no_mistakes_postgres_sql::extract_migration_facts;

fn load_state(file: &str) -> (std::path::PathBuf, SchemaState) {
    let root = fixture_root();
    let facts = extract_migration_facts(&std::fs::read_to_string(root.join(file)).unwrap());
    (root, SchemaState::from_named_files(&[(file, &facts)]))
}

#[test]
fn trigger_function_comparison_preserves_quoted_case_and_schema_scope() {
    let (root, state) = load_state("trigger-function-identity.sql");
    let result = supplement_from_file(
        &state,
        Some("public"),
        &root,
        "trigger-function-identity-catalog.json",
        &FsSources,
    )
    .unwrap();
    let conflicts: Vec<_> = result
        .conflicts
        .iter()
        .map(|conflict| conflict.object.as_str())
        .collect();
    assert_eq!(
        conflicts,
        [
            "trigger:public.accounts.drift_case",
            "trigger:public.accounts.drift_schema_case",
            "trigger:public.accounts.drift_unqualified_other_schema",
        ],
        "{:?}",
        result.conflicts
    );
}

#[test]
fn unscoped_catalog_matches_unqualified_trigger_functions_by_exact_name() {
    let (root, state) = load_state("trigger-function-identity-unscoped.sql");
    let result = supplement_from_file(
        &state,
        None,
        &root,
        "trigger-function-identity-unscoped.json",
        &FsSources,
    )
    .unwrap();
    let conflicts: Vec<_> = result
        .conflicts
        .iter()
        .map(|conflict| conflict.object.as_str())
        .collect();
    assert_eq!(
        conflicts,
        ["trigger:public.orders.unqual_case_drift"],
        "{:?}",
        result.conflicts
    );
}

#[test]
fn same_function_falls_back_to_parsed_triggers_when_replayed_trigger_is_absent() {
    let (_, state) = load_state("trigger-function-identity.sql");
    let relation = state.relations.values().next().unwrap();
    let base = parse_trigger(
        "CREATE TRIGGER t AFTER INSERT ON accounts FOR EACH ROW EXECUTE FUNCTION public.\"AuditFn\"()",
    )
    .unwrap();
    let unqualified_upper = parse_trigger(
        "CREATE TRIGGER t AFTER INSERT ON accounts FOR EACH ROW EXECUTE FUNCTION \"AuditFn\"()",
    )
    .unwrap();
    let unqualified_lower = parse_trigger(
        "CREATE TRIGGER t AFTER INSERT ON accounts FOR EACH ROW EXECUTE FUNCTION auditfn()",
    )
    .unwrap();
    let qualified_lower = parse_trigger(
        "CREATE TRIGGER t AFTER INSERT ON accounts FOR EACH ROW EXECUTE FUNCTION public.auditfn()",
    )
    .unwrap();

    assert!(super::same_function(
        relation,
        "missing_trigger",
        &base,
        &unqualified_upper,
        Some("public"),
    ));
    assert!(super::same_function(
        relation,
        "missing_trigger",
        &base,
        &unqualified_upper,
        None,
    ));
    assert!(!super::same_function(
        relation,
        "missing_trigger",
        &base,
        &unqualified_lower,
        None,
    ));
    assert!(super::same_function(
        relation,
        "missing_trigger",
        &unqualified_upper,
        &unqualified_upper,
        None,
    ));
    assert!(!super::same_function(
        relation,
        "missing_trigger",
        &base,
        &qualified_lower,
        Some("public"),
    ));
}
