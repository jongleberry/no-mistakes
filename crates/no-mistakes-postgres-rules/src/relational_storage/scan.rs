use super::{
    alias::{self, alias_matches},
    compile::Compiled,
    findings::{self, RawColumn},
    types::{self, Policy},
};
use no_mistakes_postgres_engine::{CatalogColumn, CatalogTable, SchemaCatalog};
use no_mistakes_postgres_sql::SchemaCoverageCategory as Category;
use no_mistakes_rule_kernel::finding::{sort_findings, RuleFinding};
use std::collections::{BTreeMap, BTreeSet};

pub fn evaluate(compiled: &Compiled, catalog: &SchemaCatalog, path: &str) -> Vec<RuleFinding> {
    let path = path.replace('\\', "/");
    let raw = raw_columns(compiled, catalog);
    let shaped = shaped_aliases(compiled, catalog, &raw);
    let audit_aliases = [
        Category::Columns,
        Category::Constraints,
        Category::Partitions,
    ]
    .into_iter()
    .all(|category| catalog.shape_inventory_complete(category));
    let mut findings = findings::policy_findings(compiled, &raw, &shaped, &path);
    findings.extend(findings::alias_findings(
        compiled,
        &raw,
        &shaped,
        &path,
        audit_aliases,
    ));
    if catalog.can_audit_relation_allowances() {
        findings.extend(findings::stale_entries(
            "opaqueIds",
            &compiled.opaque_ids,
            &raw,
            |policy| matches!(policy, Policy::Identifier(_)),
            &path,
        ));
        findings.extend(findings::stale_entries(
            "opaqueJson",
            &compiled.opaque_json,
            &raw,
            |policy| matches!(policy, Policy::Json(_)),
            &path,
        ));
    }
    sort_findings(&mut findings);
    findings
}

fn raw_columns(compiled: &Compiled, catalog: &SchemaCatalog) -> BTreeMap<String, RawColumn> {
    let enums = types::enum_keys(catalog);
    let mut raw = BTreeMap::new();
    for table in catalog.logical_tables() {
        for column in &table.columns {
            let Some(policy) = types::classify(
                &column.data_type,
                &compiled.allowed,
                &compiled.encoded,
                &enums,
            ) else {
                continue;
            };
            if matches!(policy, Policy::Identifier(_)) && identifier_exempt(catalog, table, column)
            {
                continue;
            }
            raw.insert(
                findings::object_key(&table.name, &column.name),
                RawColumn {
                    table: table.name.clone(),
                    column: column.name.clone(),
                    line: catalog.column_line(&table.name, &column.name),
                    policy,
                },
            );
        }
    }
    raw
}

fn identifier_exempt(
    catalog: &SchemaCatalog,
    table: &CatalogTable,
    column: &CatalogColumn,
) -> bool {
    !catalog.shape_category_known(&table.name, Category::Constraints)
        || alias::is_identity(&column.identity)
        || alias::is_primary_key(table, &column.name)
        || alias::is_foreign_key(table, &column.name)
        || catalog
            .skipped()
            .dropped_foreign_key(&table.name, &column.name)
        || catalog
            .skipped()
            .dropped_primary_key_column(&table.name, &column.name)
}

fn shaped_aliases(
    compiled: &Compiled,
    catalog: &SchemaCatalog,
    raw: &BTreeMap<String, RawColumn>,
) -> BTreeSet<String> {
    compiled
        .aliases
        .iter()
        .filter(|object| alias_shape_matches(catalog, raw, object))
        .cloned()
        .collect()
}

fn alias_shape_matches(
    catalog: &SchemaCatalog,
    raw: &BTreeMap<String, RawColumn>,
    object: &str,
) -> bool {
    let Some(column) = raw.get(object) else {
        return false;
    };
    matches!(column.policy, Policy::Identifier(_))
        && catalog
            .logical_tables()
            .any(|table| table.name == column.table && alias_matches(table, &column.column))
}
