//! Generated columns of an upsert target that the catalog declares.
use super::catalog_schema::{
    column_matches, missing_ancestor, parse_generated_sources, ResolvedGeneratedColumn,
    TargetSchema,
};
use crate::catalog::{CatalogTable, SchemaCatalog};

pub(super) fn resolve(catalog: &SchemaCatalog, table: &CatalogTable) -> TargetSchema {
    let missing_partition_ancestor = missing_ancestor(catalog, &table.name);
    if let Some(kept) = catalog.kept_generated_columns(&table.name) {
        return TargetSchema::Resolved {
            generated_columns: kept
                .iter()
                .map(|(name, expression)| generated_column(name, expression.as_deref()))
                .collect(),
            non_generated_columns: Vec::new(),
            columns_complete: true,
            columns_gap: String::new(),
            missing_partition_ancestor,
        };
    }
    TargetSchema::Resolved {
        generated_columns: table
            .columns
            .iter()
            .filter(|column| column.generated.is_some())
            .map(|column| generated_column(&column.name, column.generated_expression.as_deref()))
            .collect(),
        non_generated_columns: table
            .columns
            .iter()
            .filter(|column| column.generated.is_none())
            .map(|column| (column.name.clone(), true))
            .collect(),
        // Replay leaves the column list empty when it cannot prove it.
        columns_complete: !table.columns.is_empty(),
        columns_gap: catalog
            .generated_columns_gap(&table.name)
            .map_or_else(String::new, |(file, line)| {
                format!("; its columns are unknown since {file}:{line}")
            }),
        missing_partition_ancestor,
    }
}

pub(super) fn first_unproven_arbiter<'a>(
    arbiter_cols: &'a [String],
    generated: &[ResolvedGeneratedColumn],
    non_generated: &[(String, bool)],
) -> Option<&'a str> {
    arbiter_cols
        .iter()
        .find(|candidate| {
            !generated
                .iter()
                .any(|col| column_matches(candidate, &col.name, col.exact_case))
                && !non_generated
                    .iter()
                    .any(|(name, exact)| column_matches(candidate, name, *exact))
        })
        .map(String::as_str)
}

fn generated_column(name: &str, expression: Option<&str>) -> ResolvedGeneratedColumn {
    ResolvedGeneratedColumn {
        name: name.to_owned(),
        exact_case: true,
        sources: parse_generated_sources(expression),
    }
}
