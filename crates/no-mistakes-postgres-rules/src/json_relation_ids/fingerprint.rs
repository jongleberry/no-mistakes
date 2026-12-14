use super::{CompiledOptions, RULE_ID};
use no_mistakes_postgres_engine::{CatalogTable, SchemaCatalog};
use no_mistakes_postgres_sql::erased_visit_fn::visit_expressions;
use no_mistakes_postgres_sql::idents::ident_key;
use no_mistakes_rule_kernel::finding::RuleFinding;
use sqlparser::ast::Expr;
use std::collections::BTreeSet;
use std::ops::ControlFlow;

pub fn scan(
    opts: &CompiledOptions,
    catalog: &SchemaCatalog,
    path: &str,
    allows: &impl Fn(&str, &str) -> bool,
) -> Vec<RuleFinding> {
    let Some(pattern) = &opts.fingerprint_name_pattern else {
        return Vec::new();
    };
    let path = no_mistakes_invocation::RepoPath::slash_portable_display(std::path::Path::new(path));
    let mut findings = Vec::new();
    for table in catalog.tables() {
        for column in &table.columns {
            if !matches!(
                column.data_type.to_ascii_lowercase().as_str(),
                "bytea" | "text" | "pg_catalog.bytea" | "pg_catalog.text"
            ) || !pattern.is_match(&column.name)
            {
                continue;
            }
            for key in unique_keys(catalog, table, &column.name) {
                if allows(&table.name, &column.name) {
                    continue;
                }
                let (file, line) = catalog
                    .migration_column_location(&table.name, &column.name)
                    .map_or_else(
                        || {
                            (
                                path.as_str(),
                                catalog.column_line(&table.name, &column.name),
                            )
                        },
                        |location| (location.file.as_str(), location.line),
                    );
                findings.push(RuleFinding {
                    causes: Vec::new(),
                    rule: RULE_ID.to_string(),
                    file: file.to_owned(),
                    line,
                    message: format!(
                        "{file}:{line}: column {}.{} matches fingerprintNamePattern and is part of UNIQUE key {key}; confirm a relational key exists, or allow the column with a reason",
                        table.name, column.name
                    ),
                    import: None,
                    target: Some(format!("column:{}.{}", table.name, column.name)),
                    uncovered_lines: Vec::new(),
                });
            }
        }
    }
    findings
}

fn unique_keys<'a>(
    catalog: &'a SchemaCatalog,
    table: &'a CatalogTable,
    column: &str,
) -> BTreeSet<&'a str> {
    table
        .unique_constraints
        .iter()
        .filter(|key| key.columns.iter().any(|name| name == column))
        .map(|key| key.name.as_str())
        .chain(
            table
                .indexes
                .iter()
                .filter(|index| {
                    index.unique
                        && index
                            .keys
                            .iter()
                            .any(|key| key.column.as_deref() == Some(column))
                })
                .map(|index| index.name.as_str()),
        )
        .chain(
            catalog
                .bounded_unique_indexes_for_scan(&table.name, true)
                .iter()
                .filter(|index| {
                    index
                        .keys
                        .iter()
                        .any(|expr| references_column(expr, catalog, table, column))
                })
                .map(|index| index.name.as_str()),
        )
        .collect()
}

fn references_column(
    expr: &Expr,
    catalog: &SchemaCatalog,
    table: &CatalogTable,
    column: &str,
) -> bool {
    visit_expressions(expr, |expr| {
        let refers = match expr {
            Expr::Identifier(ident) => ident_key(ident) == column,
            Expr::CompoundIdentifier(parts) => parts.last().is_some_and(|ident| {
                ident_key(ident) == column
                    && catalog
                        .relation(
                            &parts[..parts.len() - 1]
                                .iter()
                                .map(ToString::to_string)
                                .collect::<Vec<_>>()
                                .join("."),
                        )
                        .is_some_and(|owner| owner.name == table.name)
            }),
            // Function names and literal text are not column references.
            _ => false,
        };
        if refers {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    })
    .is_break()
}

#[cfg(test)]
mod tests;
