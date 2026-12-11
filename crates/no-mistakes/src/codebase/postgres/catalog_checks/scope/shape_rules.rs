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

pub(in crate::codebase::postgres::catalog_checks) fn report_incomplete(
    catalog: &no_mistakes_postgres_engine::SchemaCatalog,
    rule: &crate::config::v2::schema::RuleDef,
    reports: &mut super::super::Reports,
) {
    use no_mistakes_postgres_engine::SchemaCoverageCategory as Category;
    let columns = Category::Columns;
    let constraints = Category::Constraints;
    let partitions = Category::Partitions;
    let indexes = Category::Indexes;
    let triggers = Category::Triggers;
    let needed: &[Category] = match rule.rule.as_str() {
        "postgres-array-columns" => &[columns, partitions],
        "postgres-column-naming" if rule.options.get("foreignKeys").is_none() => {
            &[columns, partitions]
        }
        "postgres-key-column-types" => &[columns, constraints, indexes],
        "postgres-status-with-lifecycle-timestamps" | "postgres-required-comments" => {
            &[columns, partitions]
        }
        "postgres-object-naming" => &[columns, partitions, indexes, triggers],
        "postgres-table-shape" | "postgres-catalog-counts" => {
            &[columns, constraints, partitions, indexes, triggers]
        }
        _ => &[columns, constraints, partitions],
    };
    let uncertain_array_exemption = rule.rule == "postgres-array-columns"
        && rule
            .options
            .get("allowEnumElements")
            .and_then(serde_yaml::Value::as_bool)
            == Some(true)
        && catalog.logical_tables().any(|table| {
            table
                .columns
                .iter()
                .any(|column| column.uncertain_type_owner && column.data_type.ends_with("[]"))
        });
    if uncertain_array_exemption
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
