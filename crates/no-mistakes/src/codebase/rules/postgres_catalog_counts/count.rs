use super::options::{Kind, Shape};
use crate::codebase::postgres::{decoded_parts, CatalogTable, SchemaCatalog};
use crate::config::v2::schema::RuleDef;
use std::collections::BTreeSet;

pub(super) fn objects(catalog: &SchemaCatalog, shape: &Shape) -> anyhow::Result<BTreeSet<String>> {
    if shape.kind.is_trigger_body() {
        return Ok(catalog
            .trigger_body_kinds()?
            .iter()
            .filter(|kind| match shape.kind {
                Kind::TriggerCrossTableWrite => kind.cross_table_write,
                _ => kind.row_lock,
            })
            .filter(|kind| !excluded(shape, &kind.function))
            .map(|kind| kind.function.clone())
            .collect());
    }
    let mut names = BTreeSet::new();
    for table in catalog.logical_tables() {
        for name in select(table, shape) {
            if !excluded(shape, &name) {
                names.insert(name);
            }
        }
    }
    Ok(names)
}

fn excluded(shape: &Shape, name: &str) -> bool {
    shape.exclude.iter().any(|pattern| pattern.is_match(name))
}

fn select(table: &CatalogTable, shape: &Shape) -> Vec<String> {
    let matches = |name: &str| {
        shape
            .pattern
            .as_ref()
            .is_some_and(|pattern| pattern.is_match(name))
    };
    let table_match = match &shape.kind {
        Kind::Tables => true,
        Kind::TriggerCrossTableWrite
        | Kind::TriggerRowLock
        | Kind::SqlShape { .. }
        | Kind::SqlUnanalyzable => false,
        Kind::TableColumns { columns } => columns
            .iter()
            .all(|name| table.columns.iter().any(|column| column.name == *name)),
        Kind::TableName { .. } => matches(&decoded_parts(&table.name).join(".")),
        Kind::TableIndexCount { above } => table.indexes.len() > *above,
        Kind::ColumnName { .. } => {
            return table
                .columns
                .iter()
                .filter(|column| matches(&column.name))
                .map(|column| member_name(table, &column.name))
                .collect()
        }
        Kind::Triggers => {
            return table
                .triggers
                .iter()
                .map(|trigger| member_name(table, &trigger.name))
                .collect()
        }
        Kind::Indexes => {
            return table
                .indexes
                .iter()
                .map(|index| member_name(table, &index.name))
                .collect()
        }
    };
    table_match
        .then(|| table.name.clone())
        .into_iter()
        .collect()
}

fn member_name(table: &CatalogTable, name: &str) -> String {
    if name.contains(['.', '"']) {
        return format!("{}.\"{}\"", table.name, name.replace('"', "\"\""));
    }
    format!("{}.{}", table.name, name)
}

pub(super) fn complete(catalog: &SchemaCatalog, shape: &Shape) -> anyhow::Result<bool> {
    use no_mistakes_postgres_sql::SchemaCoverageCategory as Category;
    if shape.kind.is_trigger_body() {
        return Ok(catalog.shape_inventory_complete(Category::Triggers)
            && !catalog.migration_trigger_functions_unresolved(|name, bare| {
                excluded_function(shape, name, bare)
            })?);
    }
    let categories: &[Category] = match shape.kind {
        Kind::ColumnName { .. } | Kind::TableColumns { .. } => &[Category::Columns],
        Kind::Indexes | Kind::TableIndexCount { .. } => &[Category::Indexes],
        Kind::Triggers => &[Category::Triggers],
        _ => &[],
    };
    Ok(catalog.shape_inventory_complete(Category::Partitions)
        && categories
            .iter()
            .all(|category| catalog.shape_inventory_complete(*category)))
}

pub(crate) fn trigger_functions_unresolved(catalog: &SchemaCatalog, rule: &RuleDef) -> bool {
    super::options::trigger_body_shapes(rule).is_ok_and(|shapes| {
        shapes.iter().any(|shape| {
            matches!(
                catalog.migration_trigger_functions_unresolved(|name, bare| excluded_function(
                    shape, name, bare
                )),
                Ok(true)
            )
        })
    })
}

pub(super) fn location<'a>(
    catalog: &SchemaCatalog,
    shape: &Shape,
    added: impl Iterator<Item = &'a String>,
) -> Option<(String, usize)> {
    let kind = match shape.kind {
        Kind::ColumnName { .. } => "column",
        Kind::Indexes => "index",
        Kind::Triggers => "trigger",
        Kind::TriggerCrossTableWrite | Kind::TriggerRowLock => "function",
        _ => "table",
    };
    added
        .filter_map(|name| {
            let object = format!("{kind}:{name}");
            catalog.migration_object_location(&object).or_else(|| {
                let mut parts = no_mistakes_postgres_sql::sql_names::parts(name);
                let member = parts.pop()?;
                let member = decoded_parts(&member).join(".");
                catalog.migration_object_location(&format!("{kind}:{}.{member}", parts.join(".")))
            })
        })
        .min()
        .map(|origin| (origin.file.clone(), origin.line))
}

fn excluded_function(shape: &Shape, name: &str, unknown_owner: bool) -> bool {
    // Starting the search at the dot forbids consuming any schema bytes.
    // Rust regex can inspect the preceding character only through anchors
    // and word boundaries. Cover both word and non-word endings, with no
    // start-of-line assumption, as well as the unqualified key.
    excluded(shape, name)
        && (!unknown_owner
            || ["x", "$"].iter().all(|prefix| {
                let qualified = format!("{prefix}.{name}");
                shape
                    .exclude
                    .iter()
                    .any(|pattern| pattern.is_match_at(&qualified, prefix.len()))
            }))
}
