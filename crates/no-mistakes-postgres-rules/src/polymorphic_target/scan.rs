use super::{Compiled, RULE_ID};
use no_mistakes_postgres_engine::{
    catalog_finding, AllowList, CatalogObjectRef, CatalogTable, SchemaCatalog,
};
use no_mistakes_rule_kernel::finding::{sort_findings, RuleFinding};
use std::collections::BTreeSet;

const FIX_ADVICE: &str = "use one nullable foreign key per target table plus a CHECK that exactly one is set, or a separate table per target";

pub fn evaluate(compiled: &Compiled, catalog: &SchemaCatalog, path: &str) -> Vec<RuleFinding> {
    let allow = compiled.allow.clone().bind_catalog_columns(catalog);
    let mut used = vec![false; allow.entry_objects().count()];
    let mut findings = Vec::new();
    for table in catalog.logical_tables() {
        table_findings(
            compiled,
            &allow,
            catalog,
            table,
            path,
            &mut used,
            &mut findings,
        );
    }
    let consumed: Vec<usize> = used
        .iter()
        .enumerate()
        .filter_map(|(index, &was_used)| was_used.then_some(index))
        .collect();
    let mut findings = allow.apply_with(
        path,
        findings,
        |finding| finding,
        |finding| finding,
        &consumed,
    );
    sort_findings(&mut findings);
    findings
}

fn table_findings(
    compiled: &Compiled,
    allow: &AllowList,
    catalog: &SchemaCatalog,
    table: &CatalogTable,
    path: &str,
    used: &mut [bool],
    findings: &mut Vec<RuleFinding>,
) {
    let column_names: BTreeSet<&str> = table
        .columns
        .iter()
        .map(|column| column.name.as_str())
        .collect();
    let fk_columns: BTreeSet<&str> = table
        .foreign_keys
        .iter()
        .flat_map(|key| key.columns.iter().map(String::as_str))
        .collect();
    for column in &table.columns {
        let Some(prefix) = column.name.strip_suffix(&compiled.type_suffix) else {
            continue;
        };
        if prefix.is_empty() {
            continue;
        }
        let id_name = format!("{prefix}{}", compiled.id_suffix);
        if !column_names.contains(id_name.as_str()) || fk_columns.contains(id_name.as_str()) {
            continue;
        }
        let id_ref = CatalogObjectRef::Column {
            table: table.name.clone(),
            column: id_name.clone(),
        };
        let type_ref = CatalogObjectRef::Column {
            table: table.name.clone(),
            column: column.name.clone(),
        };
        if mark_suppressed(used, allow.matching_objects([&id_ref, &type_ref])) {
            continue;
        }
        let object = CatalogObjectRef::Table(table.name.clone());
        let text = match &compiled.message {
            Some(custom) => format!("columns {} and {}: {custom}", column.name, id_name),
            None => format!(
                "columns {} and {} form a polymorphic target without a foreign key on {}; {FIX_ADVICE}",
                column.name, id_name, id_name
            ),
        };
        let mut finding = catalog_finding(RULE_ID, path, &object, &text);
        finding.line = catalog.table_line(&table.name);
        findings.push(finding);
    }
}

fn mark_suppressed(used: &mut [bool], matches: impl Iterator<Item = bool>) -> bool {
    let mut suppressed = false;
    for (flag, matched) in used.iter_mut().zip(matches) {
        if matched {
            *flag = true;
            suppressed = true;
        }
    }
    suppressed
}
