use super::compile::Compiled;
use super::text::{allowed_description, display_type};
use super::RULE_ID;
use anyhow::{bail, Result};
use no_mistakes_postgres_engine::{
    catalog_finding, CatalogColumn, CatalogObjectRef, CatalogTable, SchemaCatalog,
};
use no_mistakes_postgres_sql::SchemaCoverageCategory as Category;
use no_mistakes_rule_kernel::finding::{sort_findings, RuleFinding};

pub fn evaluate(
    catalog: &SchemaCatalog,
    compiled: &Compiled,
    path: &str,
) -> Result<Vec<RuleFinding>> {
    let mut findings = Vec::new();
    for table in eligible_tables(catalog) {
        if compiled.check_primary_keys {
            if let Some(columns) = &table.primary_key {
                let name = primary_index_name(table);
                if let Some(name) = name {
                    if columns.is_empty() {
                        bail!("schemaCatalogPath {path}: primary key {}.{} has no columns; regenerate the schema catalog", table.name, name);
                    }
                    add_key_finding(
                        catalog,
                        compiled,
                        path,
                        table,
                        columns,
                        KeyKind::Primary(name),
                        &mut findings,
                    );
                } else if catalog.shape_category_known(&table.name, Category::Indexes) {
                    bail!("schemaCatalogPath {path}: table {} has a primary key but no primary index name; regenerate the schema catalog", table.name);
                }
            }
        }
        if compiled.check_foreign_keys {
            for key in &table.foreign_keys {
                if key.columns.is_empty() {
                    bail!("schemaCatalogPath {path}: foreign key {}.{} has no columns; regenerate the schema catalog", table.name, key.name);
                }
                add_key_finding(
                    catalog,
                    compiled,
                    path,
                    table,
                    &key.columns,
                    KeyKind::Foreign {
                        name: &key.name,
                        referenced_table: &key.referenced_table,
                    },
                    &mut findings,
                );
            }
        }
    }
    if let Some(message) = compiled
        .message
        .as_deref()
        .filter(|message| !message.trim().is_empty())
    {
        for finding in &mut findings {
            finding.message = format!(
                "{}: {}: {message}",
                finding.file,
                finding.target.as_deref().unwrap_or_default()
            );
        }
    }
    sort_findings(&mut findings);
    let allow = compiled.allow.clone().bind_catalog_columns(catalog);
    let unseen = super::evidence::unresolved_allowances(catalog, compiled, &allow);
    let audit_unused = catalog.can_audit_shape_inventory_allowances()
        || (!compiled.allow_enum_types && catalog.can_audit_relation_allowances());
    let mut findings = allow.with_unused_audit(audit_unused).apply_with(
        path,
        findings,
        |finding| finding,
        |finding| finding,
        &unseen,
    );
    sort_findings(&mut findings);
    Ok(findings)
}

pub(super) fn eligible_tables(catalog: &SchemaCatalog) -> impl Iterator<Item = &CatalogTable> {
    catalog.tables().filter(|table| {
        catalog.shape_category_known(&table.name, Category::Columns)
            && catalog.shape_non_primary_constraints_known(&table.name)
    })
}

pub(super) fn primary_index_name(table: &CatalogTable) -> Option<&str> {
    table
        .indexes
        .iter()
        .find(|index| index.primary)
        .map(|index| index.name.as_str())
}

enum KeyKind<'a> {
    Primary(&'a str),
    Foreign {
        name: &'a str,
        referenced_table: &'a str,
    },
}

fn add_key_finding(
    catalog: &SchemaCatalog,
    compiled: &Compiled,
    path: &str,
    table: &CatalogTable,
    names: &[String],
    key_kind: KeyKind<'_>,
    findings: &mut Vec<RuleFinding>,
) {
    let covered = match key_kind {
        KeyKind::Primary(_) => None,
        KeyKind::Foreign { name, .. } => catalog.covered_key_columns(&table.name, name),
    };
    let failures = names
        .iter()
        .filter(|name| !covered.is_some_and(|columns| columns.contains(*name)))
        .filter(|name| catalog.shape_column_type_known(&table.name, name))
        .filter_map(|name| {
            let column = table.columns.iter().find(|column| column.name == *name);
            if column.is_some_and(|column| {
                allowed(
                    catalog,
                    compiled,
                    column,
                    catalog
                        .shape_column_domain_type(&table.name, name)
                        .is_some(),
                )
            }) {
                None
            } else {
                Some((name.as_str(), column))
            }
        })
        .collect::<Vec<_>>();
    if failures.is_empty() {
        return;
    }
    let constraint_name = match key_kind {
        KeyKind::Primary(name) => name,
        KeyKind::Foreign { name, .. } => name,
    };
    let object = CatalogObjectRef::Constraint {
        table: table.name.clone(),
        name: constraint_name.to_string(),
    };
    let descriptions = failures
        .iter()
        .map(|(name, column)| {
            format!(
                "{} column {name}",
                column
                    .map(|column| display_type(column.authored_data_type()))
                    .unwrap_or_else(|| "unknown".into())
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    let text = match key_kind {
        KeyKind::Primary(_) => format!("primary key uses {descriptions}; use one of {}, and keep any natural key as a separate unique constraint", allowed_description(compiled)),
        KeyKind::Foreign { referenced_table, .. } => format!("foreign key uses {descriptions} (references {referenced_table}); review the referenced key's type and use a compatible configured type"),
    };
    findings.push(catalog_finding(RULE_ID, path, &object, &text));
}

fn allowed(
    catalog: &SchemaCatalog,
    compiled: &Compiled,
    column: &CatalogColumn,
    is_domain: bool,
) -> bool {
    let data_type = column.authored_data_type();
    compiled
        .allowed_types
        .iter()
        .any(|value| value.eq_ignore_ascii_case(data_type))
        || (!is_domain
            && column.authored_array_type.is_none()
            && allowed_enum_type(catalog, compiled, data_type))
        || (compiled.allow_enum_types
            && !is_domain
            && column.authored_array_type.is_none()
            && catalog.enum_type(data_type).is_some())
}

fn allowed_enum_type(catalog: &SchemaCatalog, compiled: &Compiled, data_type: &str) -> bool {
    let Some(data_enum) = catalog.enum_type_strict(data_type) else {
        return false;
    };
    compiled
        .allowed_types
        .iter()
        .filter_map(|value| catalog.enum_type_strict(value))
        .any(|allowed_enum| allowed_enum.name == data_enum.name)
}
