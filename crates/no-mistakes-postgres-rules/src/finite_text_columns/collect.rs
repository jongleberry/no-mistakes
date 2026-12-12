use super::compile::Compiled;
use super::pin::pinned_literals_expr;
use super::scan::Seen;
use no_mistakes_postgres_engine::{CatalogColumn, CatalogTable, SchemaCatalog, SchemaProvenance};
use sqlparser::ast::Expr;

pub(super) fn collect<'a, 'b>(
    catalog: &'a SchemaCatalog,
    compiled: &'b Compiled,
    unresolved_only: bool,
) -> impl Iterator<Item = Seen<'a>> + use<'a, 'b> {
    catalog.logical_tables().flat_map(move |table| {
        let parsed_checks = std::cell::OnceCell::new();
        let ignored = compiled.ignores(&table.name);
        table.columns.iter().filter_map(move |column| {
            let unresolved = column
                .type_uncertainty
                .as_ref()
                .map(|evidence| &evidence.origin);
            let matches = match unresolved {
                Some(_) => compiled.type_may_match(column),
                None => !unresolved_only && compiled.type_matches(column.authored_data_type()),
            };
            if !matches || !candidate(catalog, column, table, compiled) {
                return None;
            }
            let parsed_checks = parsed_checks.get_or_init(|| parse_checks(table));
            Some(Seen {
                table: &table.name,
                column: &column.name,
                data_type: column.authored_data_type(),
                unresolved,
                ignored,
                complete_values: !catalog
                    .skipped()
                    .dropped_check_for_column(&table.name, &column.name),
                values: values_for(parsed_checks, &column.name),
            })
        })
    })
}

pub fn first_unknown_type<'a>(
    catalog: &'a SchemaCatalog,
    compiled: &Compiled,
) -> Option<&'a SchemaProvenance> {
    collect(catalog, compiled, true)
        .filter(|item| !item.ignored && item.violates(compiled))
        .filter_map(|item| item.unresolved)
        .min()
}

fn parse_checks(table: &CatalogTable) -> Vec<Expr> {
    let mut checks = table
        .check_constraints
        .iter()
        .filter(|check| check.validated)
        .collect::<Vec<_>>();
    checks.sort_by(|left, right| left.name.cmp(&right.name));
    checks
        .into_iter()
        .filter_map(|check| super::parse::expression(&check.definition))
        .collect()
}

fn candidate(
    catalog: &SchemaCatalog,
    column: &CatalogColumn,
    table: &CatalogTable,
    compiled: &Compiled,
) -> bool {
    if compiled.skip_generated && column.generated.is_some() {
        return false;
    }
    catalog.shape_category_known(
        &table.name,
        no_mistakes_postgres_sql::SchemaCoverageCategory::Constraints,
    ) && !sole_foreign_key(table, &column.name)
        && !catalog
            .skipped()
            .dropped_foreign_key(&table.name, &column.name)
}

fn sole_foreign_key(table: &CatalogTable, column: &str) -> bool {
    table
        .foreign_keys
        .iter()
        .any(|foreign_key| foreign_key.columns.len() == 1 && foreign_key.columns[0] == column)
}

fn values_for(checks: &[Expr], column: &str) -> Vec<String> {
    let mut pinned_checks = Vec::new();
    for check in checks {
        let Some(values) = pinned_literals_expr(check, column) else {
            continue;
        };
        pinned_checks.push(values);
    }
    let Some(mut values) = pinned_checks.first().cloned() else {
        return Vec::new();
    };
    for check_values in pinned_checks.iter().skip(1) {
        values.retain(|value| check_values.contains(value));
    }
    values
}
