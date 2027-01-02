use no_mistakes_postgres_engine::AllowEntry;
use serde::Deserialize;

mod check;
mod compile;
mod expr;
mod name;
mod scan;
mod source;
use no_mistakes_postgres_sql::schema_state::{
    SchemaRelationKind, SqlSchemaEvent, SqlSchemaEventKind, SqlSchemaTableMutation,
};
pub use source::evaluate_source;

/// Source checks and their diagnostics must see the same declarations before replay.
pub(crate) fn source_declarations(
    file: &no_mistakes_postgres_sql::SqlSchemaFileFacts,
) -> impl Iterator<Item = &SqlSchemaEvent> {
    let file = file.ddl_facts();
    file.schema_events
        .iter()
        .chain(&file.rolled_back_declarations)
        .filter(|event| {
            event.source_order.len() == 1
                && match &event.kind {
                    SqlSchemaEventKind::CreateTable(table) => {
                        table.kind != SchemaRelationKind::ForeignTable
                            && table.opaque_column_reason.is_none()
                    }
                    SqlSchemaEventKind::AlterTable {
                        mutation: SqlSchemaTableMutation::Inherit { .. },
                        ..
                    } => true,
                    _ => false,
                }
        })
}

#[derive(Default, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
enum Mode {
    #[default]
    Catalog,
    Source,
}
mod usage;

pub use compile::{compile, Compiled};
pub use scan::evaluate_with_deferrals;

pub fn evaluate(
    compiled: Compiled,
    catalog: &no_mistakes_postgres_engine::SchemaCatalog,
    usage: Option<&no_mistakes_postgres_sql::usage::SqlCatalogUsage>,
) -> anyhow::Result<Vec<no_mistakes_rule_kernel::finding::RuleFinding>> {
    evaluate_with_deferrals(compiled, catalog, usage, |_| {})
}

pub const RULE_ID: &str = "postgres-table-shape";

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    mode: Mode,
    schema_catalog_path: String,
    shapes: Vec<ShapeOptions>,
    sql_include: Vec<String>,
    report_unreferenced_objects: bool,
    report_write_only_columns: bool,
    report_discriminant_triggers: bool,
    report_duplicate_count_owners: bool,
    banned_table_patterns: Vec<BannedOptions>,
    allow: Vec<AllowEntry>,
}

impl Options {
    pub fn checks_column_types(&self) -> bool {
        self.shapes.iter().any(|shape| {
            !shape.primary_key_types.is_empty()
                || shape
                    .required_columns
                    .iter()
                    .any(|column| column.data_type.is_some())
        })
    }
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct ShapeOptions {
    name: String,
    table_pattern: String,
    match_columns: Vec<String>,
    match_column_pattern: Option<String>,
    match_primary_key_default_function: Option<String>,
    match_primary_key_column: Option<String>,
    allowed_types: Option<Vec<String>>,
    forbidden_types: Option<Vec<String>>,
    stored_columns_only: bool,
    comment_reason_tokens: Vec<String>,
    match_default_only_range_partition: bool,
    report_duplicate_column_sets: bool,
    required_columns: Vec<ColumnOptions>,
    primary_key_types: Vec<String>,
    forbidden_columns: Vec<String>,
    required_triggers: Vec<TriggerOptions>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct GeneratedFromOptions {
    function: String,
    column: String,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct ColumnOptions {
    name: Option<String>,
    names: Option<Vec<String>>,
    name_pattern: Option<String>,
    #[serde(rename = "type")]
    data_type: Option<String>,
    nullable: Option<bool>,
    foreign_key: Option<bool>,
    on_delete: Option<String>,
    references: Option<Vec<String>>,
    generated_from: Option<GeneratedFromOptions>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct TriggerOptions {
    function: String,
    timing: Option<String>,
    events: Option<Vec<String>>,
    for_each_row: Option<bool>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
struct BannedOptions {
    pattern: String,
    message: String,
}

pub fn merge_usage(
    selected: Vec<&no_mistakes_postgres_sql::SqlSchemaFileFacts>,
) -> anyhow::Result<no_mistakes_postgres_sql::usage::SqlCatalogUsage> {
    use anyhow::{ensure, Context};
    use no_mistakes_postgres_sql::usage::SqlCatalogUsage;
    ensure!(
        !selected.is_empty(),
        "{RULE_ID} option sqlInclude: no production SQL files matched"
    );
    let mut usage = SqlCatalogUsage::default();
    for file in selected {
        let referenced = file.catalog_usage.as_ref().with_context(|| {
            format!(
                "{}: could not verify catalog usage in this SQL file",
                file.path.display()
            )
        })?;
        usage.merge(referenced);
    }
    Ok(usage)
}

#[cfg(test)]
mod tests;
