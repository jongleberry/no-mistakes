pub(crate) fn is_shape_rule(rule: &str) -> bool {
    matches!(
        rule,
        "postgres-array-columns"
            | "postgres-catalog-counts"
            | "postgres-column-check-constraints"
            | "postgres-column-naming"
            | "postgres-finite-text-columns"
            | "postgres-key-column-types"
            | "postgres-object-naming"
            | "postgres-polymorphic-target"
            | "postgres-relational-storage"
            | "postgres-required-comments"
            | "postgres-status-with-lifecycle-timestamps"
            | "postgres-table-shape"
    )
}

/// Whether a postgres-required-comments application checks column comments.
/// The default object selection is table-only, so only an explicit `column`
/// entry makes the scan consume column evidence.
pub(in crate::codebase::postgres::catalog_checks) fn checks_column_comments(
    rule: &crate::config::v2::schema::RuleDef,
) -> bool {
    rule.rule == "postgres-required-comments"
        && rule
            .options
            .get("objects")
            .and_then(serde_yaml::Value::as_sequence)
            .is_some_and(|objects| {
                objects
                    .iter()
                    .any(|object| object.as_str() == Some("column"))
            })
}

/// The coverage categories each shape rule's scan actually consumes. Strict
/// replay gap selection and the incomplete-evidence warning share this mapping
/// so a gap in evidence the rule never reads cannot fail or skip it.
pub(in crate::codebase::postgres::catalog_checks) fn consumed_categories(
    rule: &crate::config::v2::schema::RuleDef,
) -> &'static [no_mistakes_postgres_engine::SchemaCoverageCategory] {
    use no_mistakes_postgres_engine::SchemaCoverageCategory as Category;
    match rule.rule.as_str() {
        "postgres-array-columns" => &[Category::Columns, Category::Partitions],
        "postgres-column-naming" if rule.options.get("foreignKeys").is_none() => {
            &[Category::Columns, Category::Partitions]
        }
        "postgres-key-column-types" => {
            &[Category::Columns, Category::Constraints, Category::Indexes]
        }
        // Comment state is filed under the columns coverage bucket, so even a
        // table-only application consumes column-category gaps: a conditional
        // comment mutation must fail strict replay for it either way.
        "postgres-status-with-lifecycle-timestamps" | "postgres-required-comments" => {
            &[Category::Columns, Category::Partitions]
        }
        "postgres-object-naming" => &[
            Category::Columns,
            Category::Partitions,
            Category::Indexes,
            Category::Triggers,
        ],
        "postgres-table-shape" | "postgres-catalog-counts" => &[
            Category::Columns,
            Category::Constraints,
            Category::Partitions,
            Category::Indexes,
            Category::Triggers,
        ],
        _ => &[
            Category::Columns,
            Category::Constraints,
            Category::Partitions,
        ],
    }
}

pub(in crate::codebase::postgres::catalog_checks) fn report_incomplete(
    catalog: &no_mistakes_postgres_engine::SchemaCatalog,
    rule: &crate::config::v2::schema::RuleDef,
    reports: &mut super::super::Reports,
) {
    let needed = consumed_categories(rule);
    let unresolved_column = match rule.rule.as_str() {
        "postgres-array-columns" => rule.try_rule_options().ok().and_then(|options| {
            no_mistakes_postgres_rules::array_columns::first_unknown_array_type(catalog, &options)
        }),
        "postgres-finite-text-columns" => {
            use no_mistakes_postgres_rules::finite_text_columns::{compile, first_unknown_type};
            rule.try_rule_options()
                .and_then(|options| compile(&options, None))
                .ok()
                .and_then(|compiled| first_unknown_type(catalog, &compiled))
        }
        "postgres-status-with-lifecycle-timestamps" => {
            use no_mistakes_postgres_rules::status_with_lifecycle_timestamps::{
                compile_options, first_unknown_type,
            };
            rule.try_rule_options()
                .and_then(|options| compile_options(&options, None))
                .ok()
                .and_then(|compiled| first_unknown_type(catalog, &compiled))
        }
        "postgres-column-check-constraints"
        | "postgres-column-naming"
        | "postgres-relational-storage"
        | "postgres-table-shape" => catalog.first_unknown_shape_column_type(),
        "postgres-key-column-types" => {
            let enabled = |option| {
                rule.options
                    .get(option)
                    .and_then(serde_yaml::Value::as_bool)
                    .unwrap_or(true)
            };
            no_mistakes_postgres_rules::key_column_types::first_unknown_key_type(
                catalog,
                enabled("checkPrimaryKeys"),
                enabled("checkForeignKeys"),
            )
        }
        "postgres-required-comments" => rule.try_rule_options().ok().and_then(|options| {
            no_mistakes_postgres_rules::required_comments::first_unknown_comment(catalog, &options)
        }),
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
    let unresolved_view_presence = catalog.has_unobserved_view_moves()
        && rule.rule == "postgres-required-comments"
        && rule
            .options
            .get("objects")
            .and_then(serde_yaml::Value::as_sequence)
            .is_some_and(|objects| {
                objects
                    .iter()
                    .any(|object| matches!(object.as_str(), Some("view" | "materialized-view")))
            });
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
