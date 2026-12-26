use super::scoped_bindings::{collect, from_configured_module, matched_names};
use super::{extract_embedded_sql_from_source, EmbeddedSqlOptions};
use oxc_allocator::Allocator;
use oxc_span::SourceType;
use std::path::PathBuf;

mod commonjs;
mod delayed;
mod factory;

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/postgres-facts/embedded")
        .join(name)
}

fn scan(name: &str, options: &EmbeddedSqlOptions) -> Vec<String> {
    let path = fixture(name);
    let source = std::fs::read_to_string(&path).expect("fixture");
    extract_embedded_sql_from_source(&path, &source, options)
        .calls
        .into_iter()
        .filter_map(|call| call.sql_text)
        .map(|sql| sql.trim_start_matches("SELECT id FROM ").to_string())
        .collect()
}

fn scoped(specifier: &str) -> EmbeddedSqlOptions {
    EmbeddedSqlOptions::configured(specifier, &[])
        .with_scoped_executors(&["openTransaction".into()], &["TxExecutor".into()])
}

#[test]
fn typed_parameters_are_scanned() {
    assert_eq!(
        scan("scoped-typed-params.ts", &scoped("@example/db")),
        [
            "plain_param",
            "optional_param",
            "arrow_param",
            "union_param",
            "destructured_param"
        ]
    );
}

#[test]
fn inline_type_specifier_alias_is_scanned() {
    assert_eq!(
        scan(
            "scoped-typed-inline-type-specifier.ts",
            &scoped("@example/db")
        ),
        ["inline_type_specifier"]
    );
}

#[test]
fn same_name_outside_the_declaring_scope_is_not_scanned() {
    assert_eq!(
        scan("scoped-negatives.ts", &scoped("@example/db")),
        ["typed_here", "inside_block"]
    );
}

#[test]
fn every_block_kind_scopes_bindings_and_odd_shapes_do_not_bind() {
    assert_eq!(
        scan("scoped-scope-kinds.ts", &scoped("@example/db")),
        ["static_block", "switch_case", "for_init", "quoted_key"]
    );
}

#[test]
fn imports_from_another_module_do_not_match() {
    assert!(scan("scoped-different-module.ts", &scoped("@example/db")).is_empty());
}

#[test]
fn subpath_imports_of_the_specifier_match() {
    assert_eq!(
        scan("scoped-subpath-imports.ts", &scoped("@example/db")),
        ["subpath_factory", "subpath_type", "subpath_inline_type"]
    );
}

#[test]
fn modules_sharing_only_a_string_prefix_do_not_match() {
    assert!(scan("scoped-lookalike-modules.ts", &scoped("@example/db")).is_empty());
}

#[test]
fn empty_specifier_matches_any_module() {
    assert_eq!(
        scan("scoped-any-module.ts", &scoped("")),
        ["any_module_factory", "any_module_type"]
    );
}

#[test]
fn defaults_leave_findings_unchanged() {
    // Same source, options absent: only the imported `query` executor is found.
    let baseline = EmbeddedSqlOptions::configured("@example/db", &[]);
    assert_eq!(scan("scoped-defaults.ts", &baseline), ["imported_query"]);
    assert_eq!(
        baseline,
        EmbeddedSqlOptions::configured("@example/db", &[]).with_scoped_executors(&[], &[])
    );
    assert_eq!(
        scan("scoped-defaults.ts", &scoped("@example/db")),
        ["imported_query", "factory_default_off", "type_default_off"]
    );
}

#[test]
fn scoped_names_are_sorted_and_deduplicated() {
    let options = EmbeddedSqlOptions::configured("", &[]).with_scoped_executors(
        &["b".into(), "a".into(), "b".into()],
        &["z".into(), "z".into()],
    );
    assert_eq!(options.executor_factory_names, ["a", "b"]);
    assert_eq!(options.executor_type_names, ["z"]);
}

fn matched(name: &str, options: &EmbeddedSqlOptions) -> (Vec<String>, Vec<String>) {
    let path = fixture(name);
    let source = std::fs::read_to_string(&path).expect("fixture");
    let facts = extract_embedded_sql_from_source(&path, &source, options);
    (facts.matched_factory_names, facts.matched_type_names)
}

#[test]
fn matched_names_record_configured_imports_from_the_module_and_subpaths() {
    assert_eq!(
        matched("scoped-subpath-imports.ts", &scoped("@example/db")),
        (
            vec!["openTransaction".to_string()],
            vec!["TxExecutor".to_string()]
        )
    );
}

#[test]
fn matched_names_ignore_lookalike_modules() {
    assert_eq!(
        matched("scoped-lookalike-modules.ts", &scoped("@example/db")),
        (Vec::new(), Vec::new())
    );
}

#[test]
fn from_configured_module_matches_exact_subpaths_and_rejects_sibling_prefixes() {
    assert!(from_configured_module("@example/db", "@example/db"));
    assert!(from_configured_module("@example/db/types", "@example/db"));
    assert!(!from_configured_module("@example/dbx", "@example/db"));
    assert!(from_configured_module("anything", ""));
}

#[test]
fn collect_and_matched_names_bind_scoped_spans_from_saved_fixtures() {
    let path = fixture("scoped-subpath-imports.ts");
    let source = std::fs::read_to_string(&path).expect("fixture");
    let options = scoped("@example/db");
    let allocator = Allocator::default();
    let parsed = no_mistakes_ts_facts::ast::parse(&path, &allocator, &source, SourceType::ts());
    assert_eq!(
        matched_names(&parsed.program, &options),
        (
            vec!["openTransaction".to_string()],
            vec!["TxExecutor".to_string()]
        )
    );
    let collected = collect(&parsed.program, &options);
    assert!(!collected.executors.delayed_reference(0));
    let query_offset = source
        .find("subpath_factory")
        .expect("factory call in fixture") as u32;
    assert!(collected.executors.contains("tx", query_offset));
}

#[test]
fn executor_intersections_match_only_receiver_types() {
    assert_eq!(
        scan("../scoped-intersections.ts", &scoped("@example/db")),
        [
            "direct_call",
            "wrapped_member",
            "generic_member",
            "destructured_call"
        ]
    );
}
