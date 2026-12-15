use super::comment_evidence::{categories, checks_column_comments};
pub(crate) use no_mistakes_postgres_engine::catalog_checks::is_shape_rule;

pub(in crate::codebase::postgres::catalog_checks) fn consumed_categories(
    rule: &crate::config::v2::schema::RuleDef,
) -> &'static [no_mistakes_postgres_engine::SchemaCoverageCategory] {
    no_mistakes_postgres_engine::catalog_checks::consumed_categories(
        &rule.rule,
        rule.options.get("foreignKeys").is_some(),
        || categories(rule),
    )
}

pub(in crate::codebase::postgres::catalog_checks) fn report_incomplete(
    catalog: &no_mistakes_postgres_engine::SchemaCatalog,
    rule: &crate::config::v2::schema::RuleDef,
    reports: &mut super::super::Reports,
) {
    let needed = consumed_categories(rule);
    let unresolved_column = match rule.rule.as_str() {
        "postgres-finite-text-columns" => {
            use no_mistakes_postgres_rules::finite_text_columns::{compile, first_unknown_type};
            rule.try_rule_options()
                .and_then(|options| compile(&options, None))
                .ok()
                .and_then(|compiled| first_unknown_type(catalog, &compiled))
        }
        "postgres-column-check-constraints"
        | "postgres-column-naming"
        | "postgres-relational-storage"
        | "postgres-table-shape" => catalog.first_unknown_shape_column_type(),
        _ => None,
    };
    if let Some(origin) = unresolved_column {
        reports.warnings.insert(format!(
            "{} skipped checks with unresolved PostgreSQL column types (first at {}:{}); include their declarations in sqlInclude or supply --connection-env or schemaCatalogPath",
            rule.rule, origin.file, origin.line,
        ));
    }
    let unresolved_trigger_functions = rule.rule == "postgres-catalog-counts"
        && crate::codebase::rules::postgres_catalog_counts::trigger_functions_unresolved(
            catalog, rule,
        );
    if unresolved_trigger_functions {
        reports.warnings.insert(format!(
            "{} skipped trigger-body counts because a function declaration is unresolved. Include its SQL declaration in postgresCatalog.sqlInclude and omit postgresCatalog.schema if the function is in another schema",
            rule.rule
        ));
    }
    let unresolved_view_presence =
        catalog.has_unobserved_view_moves() && super::comment_evidence::checks_views(rule);
    // Ordering-coverage evidence resolves names and types but never comments
    // or enum definitions, so rules needing those facets stay incomplete.
    let ordering_partial = catalog.shape_has_ordering_columns()
        && (checks_column_comments(rule)
            || (rule.rule == "postgres-array-columns"
                && rule
                    .options
                    .get("allowEnumElements")
                    .and_then(serde_yaml::Value::as_bool)
                    .unwrap_or(false)));
    if unresolved_view_presence
        || ordering_partial
        || uncertain_type_checks(catalog, rule)
        || needed
            .iter()
            .any(|category| !catalog.shape_inventory_complete(*category))
    {
        reports.warnings.insert(format!(
            "{} skipped checks with incomplete migration evidence; supply --connection-env or schemaCatalogPath to resolve unknown facts",
            rule.rule
        ));
    }
}

fn uncertain_type_checks(
    catalog: &no_mistakes_postgres_engine::SchemaCatalog,
    rule: &crate::config::v2::schema::RuleDef,
) -> bool {
    let arrays_only = match rule.rule.as_str() {
        "postgres-array-columns"
            if rule
                .options
                .get("allowEnumElements")
                .and_then(serde_yaml::Value::as_bool)
                == Some(true) =>
        {
            true
        }
        "postgres-table-shape"
            if rule
                .try_rule_options::<no_mistakes_postgres_rules::table_shape::Options>()
                .is_ok_and(|options| options.checks_column_types()) =>
        {
            false
        }
        _ => return false,
    };
    catalog.logical_tables().any(|table| {
        table.columns.iter().any(|column| {
            column.uncertain_type_owner() && (!arrays_only || column.data_type.ends_with("[]"))
        })
    })
}
