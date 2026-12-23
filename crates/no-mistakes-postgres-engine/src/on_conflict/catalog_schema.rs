use crate::catalog::{decoded_parts, parse_postgres_expression, SchemaCatalog};
use crate::types::SqlSchemaFileFacts;
use no_mistakes_postgres_sql::erased_visit::VisitErased;
use no_mistakes_postgres_sql::idents::collect_column_identities;
use no_mistakes_postgres_sql::sql_names::{normalize_table_name, parts};
use no_mistakes_postgres_sql::statement_facts::SqlInsertFact;
use sqlparser::ast::{Expr, Query, Visitor};
use std::collections::BTreeSet;
use std::ops::ControlFlow;
use std::path::Path;

pub(super) struct ResolvedGeneratedColumn {
    pub name: String,
    pub exact_case: bool,
    pub sources: Result<Vec<String>, ()>,
}

pub(super) enum TargetSchema {
    MissingTable(String),
    Resolved {
        generated_columns: Vec<ResolvedGeneratedColumn>,
        non_generated_columns: Vec<(String, bool)>,
        columns_complete: bool,
        missing_partition_ancestor: Option<String>,
    },
}

pub(super) fn relation_key(
    catalog_table: &str,
    fallback_table: &str,
    schema_catalog: Option<&SchemaCatalog>,
) -> String {
    if fallback_table.is_empty() {
        return String::new();
    }
    let Some(catalog) = schema_catalog else {
        return fallback_table.to_ascii_lowercase();
    };
    let raw = if catalog_table.is_empty() {
        fallback_table
    } else {
        catalog_table
    };
    let Some(effective) = strip_database_prefix(raw, catalog) else {
        return format!("__unresolvable_db__:{raw}");
    };
    if let Some(table) = catalog.proven_relation(&effective) {
        return normalize_table_name(&table.name);
    }
    let raw_parts = parts(&effective);
    let decoded = decoded_parts(&effective);
    if raw_parts.len() == 2 && catalog.declared_schema() == Some(decoded[0].as_str()) {
        return normalize_table_name(&raw_parts[1]);
    }
    normalize_table_name(&effective)
}

pub(super) fn resolve_target(
    insert: &SqlInsertFact,
    insert_path: &Path,
    schema: &[SqlSchemaFileFacts],
    catalog: &SchemaCatalog,
) -> TargetSchema {
    let display = if insert.catalog_table.is_empty() {
        insert.table.as_str()
    } else {
        insert.catalog_table.as_str()
    };
    let Some(effective) = strip_database_prefix(display, catalog) else {
        return TargetSchema::MissingTable(display.to_string());
    };
    let shadowed = super::temp_shadow::shadowing_key(insert, insert_path, schema);
    if let Some(table) = catalog
        .proven_relation(&effective)
        .filter(|_| shadowed.is_none())
    {
        let generated_columns = table
            .columns
            .iter()
            .filter(|column| column.generated.is_some())
            .map(|column| ResolvedGeneratedColumn {
                name: column.name.clone(),
                exact_case: true,
                sources: parse_generated_sources(column.generated_expression.as_deref()),
            })
            .collect();
        let non_generated_columns = table
            .columns
            .iter()
            .filter(|column| column.generated.is_none())
            .map(|column| (column.name.clone(), true))
            .collect();
        return TargetSchema::Resolved {
            generated_columns,
            non_generated_columns,
            // Replay leaves the column list empty when it cannot prove it.
            columns_complete: !table.columns.is_empty(),
            missing_partition_ancestor: missing_ancestor(catalog, &table.name),
        };
    }
    if shadowed.is_none() && is_catalog_view(catalog, &effective) {
        return TargetSchema::MissingTable(display.to_string());
    }
    if let Some(inline) = super::catalog_inline::resolve_inline_table(
        shadowed.as_deref().unwrap_or(&effective),
        insert,
        insert_path,
        schema,
        catalog,
        shadowed.is_some(),
    ) {
        return inline;
    }
    TargetSchema::MissingTable(display.to_string())
}

pub(super) fn strip_database_prefix(raw: &str, catalog: &SchemaCatalog) -> Option<String> {
    let raw_parts = parts(raw);
    if raw_parts.len() > 3 {
        return None;
    }
    if raw_parts.len() == 3 {
        let decoded = decoded_parts(raw);
        let current = catalog.current_database()?;
        return (current == decoded[0]).then(|| format!("{}.{}", raw_parts[1], raw_parts[2]));
    }
    // A replay without a selected schema keys every table by schema, and an
    // unqualified name means `public` under the default search path.
    if raw_parts.len() == 1 && catalog.from_migrations() && catalog.declared_schema().is_none() {
        let public = format!("public.{raw}");
        if catalog.proven_relation(&public).is_some() {
            return Some(public);
        }
    }
    Some(raw.to_string())
}

fn missing_ancestor(catalog: &SchemaCatalog, start: &str) -> Option<String> {
    let mut visited = BTreeSet::new();
    visited.insert(start.to_string());
    let mut current = catalog.proven_relation(start)?;
    while let Some(parent_ref) = current.partition_of.as_deref() {
        let Some(parent) = catalog.proven_relation(parent_ref) else {
            return Some(parent_ref.to_string());
        };
        if !visited.insert(parent.name.clone()) {
            break;
        }
        current = parent;
    }
    None
}

fn is_catalog_view(catalog: &SchemaCatalog, effective: &str) -> bool {
    let normalized = normalize_table_name(effective);
    let decoded = decoded_parts(effective);
    catalog.views().any(|view| {
        normalize_table_name(&view.name) == normalized
            || (decoded.len() == 2
                && catalog.declared_schema() == Some(decoded[0].as_str())
                && decoded_parts(&view.name) == [decoded[1].clone()])
    })
}

pub(super) fn parse_generated_sources(raw: Option<&str>) -> Result<Vec<String>, ()> {
    let text = raw
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .ok_or(())?;
    let expr = parse_postgres_expression(text).ok_or(())?;
    if contains_subquery(&expr) {
        return Err(());
    }
    Ok(collect_column_identities(&expr))
}

fn contains_subquery(expr: &Expr) -> bool {
    struct SubqueryProbe;
    impl Visitor for SubqueryProbe {
        type Break = ();
        fn pre_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
            ControlFlow::Break(())
        }
    }
    expr.visit_erased(&mut SubqueryProbe).is_break()
}

#[cfg(test)]
#[path = "catalog_schema_tests.rs"]
mod tests;

pub(super) fn column_matches(left: &str, right: &str, exact_case: bool) -> bool {
    if exact_case {
        left == right
    } else {
        left.eq_ignore_ascii_case(right)
    }
}
