pub(crate) mod allocations {
    //! Count actual allocation requests only on the observing unit-test thread.
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;

    thread_local! {
        static COUNT: Cell<Option<usize>> = const { Cell::new(None) };
    }

    struct ObservedSystem;

    #[global_allocator]
    static ALLOCATOR: ObservedSystem = ObservedSystem;

    fn allocated(pointer: *mut u8) {
        if !pointer.is_null() {
            let _ = COUNT.try_with(|count| {
                if let Some(value) = count.get() {
                    count.set(Some(value + 1));
                }
            });
        }
    }

    // SAFETY: every operation forwards the original pointer/layout to System.
    unsafe impl GlobalAlloc for ObservedSystem {
        unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
            // SAFETY: the caller supplies a valid nonzero allocation layout, forwarded unchanged to System.
            let pointer = unsafe { System.alloc(layout) };
            allocated(pointer);
            pointer
        }

        unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
            // SAFETY: the caller supplies a valid nonzero allocation layout, forwarded unchanged to System.
            let pointer = unsafe { System.alloc_zeroed(layout) };
            allocated(pointer);
            pointer
        }

        unsafe fn realloc(&self, pointer: *mut u8, layout: Layout, size: usize) -> *mut u8 {
            // SAFETY: the caller supplies a live System allocation, its layout, and a valid new size.
            let pointer = unsafe { System.realloc(pointer, layout, size) };
            allocated(pointer);
            pointer
        }

        unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
            // SAFETY: the caller supplies a live System allocation and the layout used to allocate it.
            unsafe { System.dealloc(pointer, layout) };
        }
    }

    pub(crate) fn observe<T>(run: impl FnOnce() -> T) -> (T, usize) {
        struct Reset;
        impl Drop for Reset {
            fn drop(&mut self) {
                COUNT.set(None);
            }
        }
        assert!(
            COUNT.replace(Some(0)).is_none(),
            "nested allocation observation"
        );
        let reset = Reset;
        let result = run();
        let count = COUNT.take().unwrap();
        drop(reset);
        (result, count)
    }
}

use super::{
    validate::SCHEMA_VALIDATORS, validate_embedded::EMBEDDED_VALIDATORS,
    validate_graph::GRAPH_VALIDATORS, RULES,
};
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::rules::rule_set::{self, PostgresFilesystemRequest};
use no_mistakes_core::codebase::ts_source::{FileInventory, SourceStore};
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rule_kernel::validate_options::ValidationContext;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

pub(crate) fn install_for_test() {
    rule_set::install_postgres_for_test(&RULES);
}

pub(crate) fn fixture_rule_options(yaml: &str) -> serde_yaml::Value {
    let mut options: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
    if options.is_null() {
        options = serde_yaml::Value::Mapping(Default::default());
    }
    let map = options.as_mapping_mut().expect("fixture options mapping");
    map.entry(serde_yaml::Value::String("importSpecifier".into()))
        .or_insert_with(|| serde_yaml::Value::String("@example/db".into()));
    options
}

#[test]
fn registered_postgres_rules_dispatch_with_and_without_prepared_facts() {
    let config = NoMistakesConfig::default();
    let sources = Arc::new(SourceStore::new(Arc::new(FileInventory::from_paths(&[]))));
    let facts = CheckFactMap::default();
    let mut ids = BTreeSet::new();
    for &(rule_id, _) in SCHEMA_VALIDATORS.iter().chain(EMBEDDED_VALIDATORS.iter()) {
        assert!(ids.insert(rule_id), "duplicate validator for {rule_id}");
        for facts in [None, Some(&facts)] {
            let result = (RULES.run_filesystem)(PostgresFilesystemRequest {
                rule_id,
                root: Path::new("."),
                config: &config,
                files: &[],
                sources: &sources,
                facts,
                import_scope: None,
                defer_suppression: false,
            });
            assert!(
                result.expect("registered rule handled").unwrap().is_empty(),
                "{rule_id}"
            );
        }
    }
    assert_eq!(ids.len(), 41);
    let lock_reason = (RULES.run_diagnostics)(PostgresFilesystemRequest {
        rule_id: crate::postgres_lock_reason::RULE_ID,
        root: Path::new("."),
        config: &config,
        files: &[],
        sources: &sources,
        facts: Some(&facts),
        import_scope: None,
        defer_suppression: false,
    });
    assert!(lock_reason
        .expect("lock-reason diagnostics handled")
        .unwrap()
        .findings
        .is_empty());
    assert!((RULES.lock_inventory.require_standalone_application)(&config).is_err());
}

#[test]
fn registered_validators_reject_invalid_options_for_all_42_rules() {
    let config = NoMistakesConfig::default();
    let context = ValidationContext {
        root: Path::new("."),
        config: &config,
    };
    for rule_id in SCHEMA_VALIDATORS
        .iter()
        .chain(EMBEDDED_VALIDATORS.iter())
        .chain(GRAPH_VALIDATORS.iter())
        .map(|(id, _)| *id)
        .chain(std::iter::once(crate::postgres_lock_reason::RULE_ID))
    {
        let rule = RuleDef {
            rule: rule_id.to_string(),
            options: serde_yaml::Value::Bool(false),
            ..Default::default()
        };
        let result = (RULES.validate)(&rule, &context).expect("registered rule validated");
        assert!(result.is_err(), "{rule_id} must reject boolean options");
    }
}

#[test]
fn every_registered_executor_rule_decodes_extensions_with_its_actual_option_type() {
    fn decode<T: for<'de> serde::Deserialize<'de> + Default>(rule: &RuleDef) {
        rule.try_rule_options::<T>().unwrap();
    }
    let config: NoMistakesConfig = serde_yaml::from_str(include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../fixtures/config/postgres-executor-names/extra.yml"
    )))
    .unwrap();
    let mut rule = config.rules[0].clone();
    macro_rules! check {
        ($module:ident) => {{
            rule.rule = stringify!($module).replace('_', "-");
            decode::<crate::$module::Options>(&rule);
        }};
    }
    check!(postgres_no_test_state_mutation);
    check!(postgres_bounded_statements);
    check!(postgres_explicit_columns);
    check!(postgres_generated_column_predicates);
    check!(postgres_no_generated_column_writes);
    check!(postgres_required_predicates);
    check!(postgres_sql_shape_policy);
    check!(postgres_no_offset);
    check!(postgres_no_duplicate_keyed_lookups);
    check!(postgres_indexed_predicates);
    check!(postgres_no_transformed_uuid_predicates);
    check!(postgres_conflict_ordering);
    check!(postgres_lock_ordering);
    check!(postgres_idempotent_insert);
    check!(postgres_require_query_annotation);
    check!(postgres_sql_statement_policy);
    check!(postgres_json_relation_ids);
    check!(postgres_grouping_not_aggregation);
    for id in [
        "postgres-no-mutable-sql-registry",
        "postgres-no-unbounded-sql-identifier",
    ] {
        rule.rule = id.into();
        decode::<crate::postgres_sql_cross_file::Options>(&rule);
    }
}
