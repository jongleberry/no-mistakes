use no_mistakes_postgres_engine::SchemaCatalog;

pub(super) fn leads_to(
    catalog: &SchemaCatalog,
    table: &str,
    column: &str,
    targets: &[String],
) -> bool {
    let mut stack = Vec::new();
    walk(catalog, table, column, targets, &mut stack)
}

fn walk(
    catalog: &SchemaCatalog,
    table: &str,
    column: &str,
    targets: &[String],
    stack: &mut Vec<(String, String)>,
) -> bool {
    let pair = (table.to_string(), column.to_string());
    if stack.contains(&pair) {
        return false;
    }
    stack.push(pair);
    let retained = catalog.table(table).is_some_and(|relation| {
        relation.foreign_keys.iter().any(|fk| {
            edge_leads_to(
                catalog,
                &fk.columns,
                &fk.referenced_table,
                &fk.referenced_columns,
                column,
                targets,
                stack,
            )
        })
    });
    let found = retained
        || catalog
            .skipped()
            .dropped_foreign_keys(table)
            .iter()
            .any(|fk| {
                edge_leads_to(
                    catalog,
                    &fk.columns,
                    &fk.referenced_table,
                    &fk.referenced_columns,
                    column,
                    targets,
                    stack,
                )
            });
    stack.pop();
    found
}

fn edge_leads_to(
    catalog: &SchemaCatalog,
    columns: &[String],
    referenced_table: &str,
    referenced_columns: &[String],
    column: &str,
    targets: &[String],
    stack: &mut Vec<(String, String)>,
) -> bool {
    let Some(position) = columns.iter().position(|name| name == column) else {
        return false;
    };
    if columns.len() == 1 {
        return targets.iter().any(|target| target == referenced_table);
    }
    if targets.iter().any(|target| target == referenced_table) {
        return true;
    }
    referenced_columns
        .get(position)
        .is_some_and(|referenced| walk(catalog, referenced_table, referenced, targets, stack))
}
