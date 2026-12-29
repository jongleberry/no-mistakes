use no_mistakes_core::codebase::rules::rule_set::{
    PostgresCatalogIncompleteWarnings, TableNameFilter,
};
use no_mistakes_core::config::v2::schema::RuleDef;
use no_mistakes_postgres_engine::{SchemaCatalog, SchemaProvenance};

pub(crate) const HOOKS: PostgresCatalogIncompleteWarnings = PostgresCatalogIncompleteWarnings {
    finite_text_first_unknown_type,
    table_shape_checks_column_types,
    lifecycle_first_unknown_type,
    catalog_counts_trigger_functions_unresolved,
};

fn finite_text_first_unknown_type<'a>(
    catalog: &'a SchemaCatalog,
    rule: &RuleDef,
) -> Option<&'a SchemaProvenance> {
    use no_mistakes_postgres_rules::finite_text_columns::{compile, first_unknown_type};
    rule.try_rule_options()
        .and_then(|options| compile(&options, None))
        .ok()
        .and_then(|compiled| first_unknown_type(catalog, &compiled))
}

fn table_shape_checks_column_types(rule: &RuleDef) -> bool {
    rule.try_rule_options::<no_mistakes_postgres_rules::table_shape::Options>()
        .is_ok_and(|options| options.checks_column_types())
}

fn lifecycle_first_unknown_type(
    catalog: &SchemaCatalog,
    rule: &RuleDef,
    selected: TableNameFilter<'_>,
) -> Option<String> {
    use no_mistakes_postgres_rules::status_with_lifecycle_timestamps::{
        compile_options, first_unknown_type,
    };
    rule.try_rule_options()
        .and_then(|options| compile_options(&options, None))
        .ok()
        .and_then(|compiled| first_unknown_type(catalog, &compiled, selected))
}

fn catalog_counts_trigger_functions_unresolved(catalog: &SchemaCatalog, rule: &RuleDef) -> bool {
    crate::postgres_catalog_counts::trigger_functions_unresolved(catalog, rule)
}
