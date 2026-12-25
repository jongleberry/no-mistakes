#[path = "bounded_statements/blocking_query_wrappers.rs"]
mod blocking_query_wrappers;
#[path = "bounded_statements/body_probes.rs"]
mod body_probes;
#[path = "bounded_statements/caller_array_provenance.rs"]
mod caller_array_provenance;
#[path = "bounded_statements/cardinality_basics.rs"]
mod cardinality_basics;
#[path = "bounded_statements/catalog_keys.rs"]
mod catalog_keys;
#[path = "bounded_statements/conditional_table_function_inputs.rs"]
mod conditional_table_function_inputs;
#[path = "bounded_statements/copy_quoted_table.rs"]
mod copy_quoted_table;
#[path = "bounded_statements/current_database.rs"]
mod current_database;
#[path = "bounded_statements/ddl_compat_lifecycle.rs"]
mod ddl_compat_lifecycle;
#[path = "bounded_statements/ddl_search_path.rs"]
mod ddl_search_path;
#[path = "bounded_statements/derived_pins.rs"]
mod derived_pins;
#[path = "bounded_statements/domain_rows.rs"]
mod domain_rows;
#[path = "bounded_statements/domain_rows_alias.rs"]
mod domain_rows_alias;
#[path = "bounded_statements/domain_rows_alias_shapes.rs"]
mod domain_rows_alias_shapes;
#[path = "bounded_statements/domain_rows_precedence.rs"]
mod domain_rows_precedence;
#[path = "bounded_statements/domain_rows_tail.rs"]
mod domain_rows_tail;
#[path = "bounded_statements/explicit_self_alias.rs"]
mod explicit_self_alias;
#[path = "bounded_statements/fetch_expressions.rs"]
mod fetch_expressions;
#[path = "bounded_statements/issue_2961.rs"]
mod issue_2961;
#[path = "bounded_statements/issue_2961_remainder.rs"]
mod issue_2961_remainder;
#[path = "bounded_statements/issue_3116.rs"]
mod issue_3116;
#[path = "bounded_statements/issue_3151.rs"]
mod issue_3151;
#[path = "bounded_statements/issue_3151_real.rs"]
mod issue_3151_real;
#[path = "bounded_statements/issue_3394.rs"]
mod issue_3394;
#[path = "bounded_statements/issue_3396.rs"]
mod issue_3396;
#[path = "bounded_statements/issue_3436.rs"]
mod issue_3436;
#[path = "bounded_statements/issue_3437.rs"]
mod issue_3437;
#[path = "bounded_statements/issue_3452.rs"]
mod issue_3452;
#[path = "bounded_statements/issue_6181.rs"]
mod issue_6181;
#[path = "bounded_statements/json_function_outputs.rs"]
mod json_function_outputs;
#[path = "bounded_statements/legacy_single_column.rs"]
mod legacy_single_column;
#[path = "bounded_statements/multi_table_arms.rs"]
mod multi_table_arms;
#[path = "bounded_statements/nested_positive_order.rs"]
mod nested_positive_order;
#[path = "bounded_statements/nested_zero_order.rs"]
mod nested_zero_order;
#[path = "bounded_statements/nonrecursive_ctes.rs"]
mod nonrecursive_ctes;
#[path = "bounded_statements/nullable_fixed_limit.rs"]
mod nullable_fixed_limit;
#[path = "bounded_statements/partitions.rs"]
mod partitions;
#[path = "bounded_statements/prepared.rs"]
mod prepared;
#[path = "bounded_statements/recovered_table.rs"]
mod recovered_table;
#[path = "bounded_statements/recursive_depth.rs"]
mod recursive_depth;
#[path = "bounded_statements/recursive_forward.rs"]
mod recursive_forward;
#[path = "bounded_statements/referential.rs"]
mod referential;
#[path = "bounded_statements/returning_context.rs"]
mod returning_context;
#[path = "bounded_statements/returning_ctes.rs"]
mod returning_ctes;
#[path = "bounded_statements/review_table.rs"]
mod review_table;
#[path = "bounded_statements/scalar_call_array.rs"]
mod scalar_call_array;
#[path = "bounded_statements/scalar_case_projection.rs"]
mod scalar_case_projection;
#[path = "bounded_statements/scalar_subquery_key.rs"]
mod scalar_subquery_key;
#[path = "bounded_statements/schema_correlation.rs"]
mod schema_correlation;
#[path = "bounded_statements/search_path.rs"]
mod search_path;
#[path = "bounded_statements/set_operation_limits.rs"]
mod set_operation_limits;
#[path = "bounded_statements/shadow_drop.rs"]
mod shadow_drop;
#[path = "bounded_statements/standalone_table.rs"]
mod standalone_table;
#[path = "bounded_statements/table_only.rs"]
mod table_only;
#[path = "bounded_statements/table_source_association.rs"]
mod table_source_association;
#[path = "bounded_statements/temporary_bare_ownership.rs"]
mod temporary_bare_ownership;
#[path = "bounded_statements/trigger_scope.rs"]
mod trigger_scope;
#[path = "bounded_statements/view_key_evidence.rs"]
mod view_key_evidence;

use no_mistakes_postgres_engine::{extract_sql_statement_facts, SchemaCatalog, SqlBoundFact};
use no_mistakes_postgres_rules::bounded_statements::{
    evaluate::{self, offenders_with_views, Offender},
    view_bounds::ViewBounds,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn fixture_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-bounded-statements/fixture")
}

fn offenders(fact: &SqlBoundFact, catalog: &SchemaCatalog) -> Vec<Offender> {
    offenders_with_views(fact, catalog, &ViewBounds::default())
}

fn load_catalog(path: &Path) -> SchemaCatalog {
    SchemaCatalog::from_json(&std::fs::read_to_string(path).unwrap()).unwrap()
}

fn catalog() -> SchemaCatalog {
    load_catalog(&fixture_root().join("schema.json"))
}

fn domain_rows_summary(
    fixture: &str,
    schema: &str,
    sql_path: &str,
    cap: Option<u64>,
) -> BTreeMap<String, usize> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/postgres-bounded-statements")
        .join(fixture);
    let catalog = load_catalog(&root.join(schema));
    let mut views = ViewBounds::default();
    views.domain_rows = cap;
    let sql = std::fs::read_to_string(root.join(sql_path)).unwrap();
    let facts = extract_sql_statement_facts(&sql);
    assert!(!facts.parse_failed, "{facts:?}");
    let mut rows = BTreeMap::new();
    for fact in &facts.bounds {
        let judgment = evaluate::judgment_with_views(fact, &catalog, &views);
        for offender in judgment.offenders {
            let label = match offender.domain_over {
                Some(product) => format!("over {table} {product}", table = offender.table),
                None => format!("report {table}", table = offender.table),
            };
            *rows.entry(label).or_insert(0) += 1;
        }
        for accept in judgment.accepts {
            let label = format!(
                "accept {table} {product} {cap}",
                table = accept.table,
                product = accept.product,
                cap = accept.cap
            );
            *rows.entry(label).or_insert(0) += 1;
        }
    }
    rows
}

#[test]
fn unique_keys_resolve_through_the_same_identity_as_the_table() {
    let catalog = load_catalog(&fixture_root().join("schema-qualified.json"));
    assert_eq!(catalog.unique_keys("widgets"), [vec!["id".to_string()]]);
}

#[test]
fn prepared_keys_preserve_reversed_chains_and_unseeded_cycles() {
    // The 256-step scripts overflow the CLI's 1MB Windows stack, so this
    // in-process count is the check that those chains stay bounded or report
    // one finding per cycle step.
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/performance/postgres-bounds");
    for size in [16, 64, 256] {
        let name = format!("catalog-{size}.json");
        let catalog = load_catalog(&root.join(&name));
        for kind in ["reversed", "cycle"] {
            let sql = std::fs::read_to_string(root.join(format!("{kind}-{size}.sql"))).unwrap();
            let facts = extract_sql_statement_facts(&sql);
            assert!(!facts.parse_failed, "{kind}/{size}");
            assert!(!facts.bounds.is_empty(), "{kind}/{size}");
            let found: Vec<_> = facts
                .bounds
                .iter()
                .flat_map(|fact| offenders(fact, &catalog))
                .collect();
            assert_eq!(
                found.len(),
                if kind == "cycle" { size } else { 0 },
                "{kind}/{size}"
            );
        }
    }
}
