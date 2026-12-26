use super::{
    compile::{integer_type, Compiled},
    proof, RULE_ID,
};
use no_mistakes_postgres_engine::{catalog_finding, CatalogObjectRef, CatalogTable, SchemaCatalog};
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::finding::{sort_findings, RuleFinding};
use std::collections::BTreeSet;

pub fn evaluate(compiled: &Compiled, catalog: &SchemaCatalog, path: &str) -> Vec<RuleFinding> {
    let findings = catalog
        .logical_tables()
        .filter(|table| catalog.can_audit_checks(&table.name))
        .flat_map(|table| table_findings(compiled, catalog, table, path))
        .collect();
    let mut findings = compiled
        .allow
        .clone()
        .bind_catalog_columns(catalog)
        .apply_objects(findings);
    if let Some(message) = compiled.message.as_deref() {
        for finding in &mut findings {
            finding.message = with_message(Some(message), std::mem::take(&mut finding.message));
        }
    }
    sort_findings(&mut findings);
    findings
}

fn table_findings(
    compiled: &Compiled,
    catalog: &SchemaCatalog,
    table: &CatalogTable,
    path: &str,
) -> Vec<(CatalogObjectRef, RuleFinding)> {
    let selected: Vec<_> = table
        .columns
        .iter()
        .filter(|column| catalog.shape_column_type_known(&table.name, &column.name))
        .filter(|column| {
            integer_type(&column.data_type).is_some_and(|data_type| {
                compiled.requirements.iter().any(|requirement| {
                    requirement.types.contains(&data_type)
                        && requirement.pattern.is_match(&column.name)
                })
            })
        })
        .collect();
    if selected.is_empty() {
        return Vec::new();
    }
    let proven: BTreeSet<_> = table
        .check_constraints
        .iter()
        .filter(|check| check.validated)
        .flat_map(|check| proof::proven_columns(&check.definition))
        .collect();
    selected
        .into_iter()
        .filter(|column| {
            !proven.contains(&column.name)
                && !catalog
                    .skipped()
                    .dropped_check_for_column(&table.name, &column.name)
        })
        .map(|column| {
            let object = CatalogObjectRef::Column {
                table: table.name.clone(),
                column: column.name.clone(),
            };
            let sql_column = sqlparser::ast::Ident::with_quote('"', column.name.as_str());
            let default = format!(
                "{}.{} lacks a validated CHECK proving {} >= 0; add and validate CHECK ({sql_column} >= 0) to enforce non-negative values",
                table.name, column.name, column.name
            );
            let mut finding = catalog_finding(RULE_ID, path, &object, &default);
            finding.line = catalog.column_line(&table.name, &column.name);
            (object, finding)
        })
        .collect()
}
