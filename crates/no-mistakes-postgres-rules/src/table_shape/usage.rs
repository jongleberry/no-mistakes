use super::{compile::Compiled, name::has_name, scan::report};
use anyhow::{Context, Result};
use no_mistakes_postgres_engine::{CatalogObjectRef, SchemaCatalog};
use no_mistakes_postgres_sql::{decoded_parts, usage::SqlCatalogUsage};
use no_mistakes_rule_kernel::finding::RuleFinding;
use sqlparser::ast::Statement;
use std::collections::BTreeSet;

pub(super) fn collect(
    compiled: &Compiled,
    catalog: &SchemaCatalog,
    usage: &SqlCatalogUsage,
    view_evidence_ready: bool,
) -> Result<Vec<RuleFinding>> {
    let used_tables: BTreeSet<_> = usage
        .relations
        .iter()
        .flat_map(|name| {
            catalog
                .logical_partition_tables(name)
                .map(|table| &table.name)
        })
        .collect();
    let positionally_written: BTreeSet<_> = usage
        .positional_writes
        .iter()
        .flat_map(|name| {
            catalog
                .logical_partition_tables(name)
                .map(|table| &table.name)
        })
        .collect();
    let written: BTreeSet<_> = usage
        .writes
        .iter()
        .flat_map(|(name, column)| {
            catalog
                .logical_partition_tables(name)
                .map(move |table| (&table.name, column))
        })
        .collect();
    let mut findings = Vec::new();
    let write_only = compiled.write_only && view_evidence_ready;
    let mut write_only_reads = SqlCatalogUsage::default();
    if write_only {
        for view in catalog.views() {
            let query = catalog.try_view_query(&view.name).map_err(|error| {
                let object = if view.materialized {
                    CatalogObjectRef::MaterializedView(view.name.clone())
                } else {
                    CatalogObjectRef::View(view.name.clone())
                };
                let Some(origin) = catalog.migration_object_location(&object.to_string()) else {
                    return anyhow::Error::new(error);
                };
                anyhow::Error::new(error).context(format!(
                    "{}:{}: {object}: write-only columns cannot be checked because replay could not prove this view definition",
                    origin.file, origin.line
                ))
            })?;
            let mut reads =
                SqlCatalogUsage::collect(&[Statement::Query(Box::new((*query).clone()))]);
            // A routine can read application rows outside the selected catalog.
            if reads.functions.is_empty() && !reads.relations.is_empty() && reads.relations.iter().all(|source| {
                matches!(decoded_parts(source).as_slice(), [schema, _] if schema == "pg_catalog")
                    && catalog.relation(source).is_none()
            }) {
                reads.columns.clear();
            }
            write_only_reads.merge(&reads);
        }
        for function in catalog.functions() {
            let Some(language @ ("sql" | "plpgsql")) = function.language.as_deref() else {
                continue;
            };
            let body_usage = function
                .body_as_statements()
                .and_then(|body| SqlCatalogUsage::body_reads(&body, language == "plpgsql"))
                .with_context(|| {
                    format!(
                        "{}: could not verify column reads in function {}",
                        compiled.schema_catalog_path, function.name
                    )
                })?;
            write_only_reads.merge(&body_usage);
        }
    }
    let wildcard_reads = catalog_wildcard_reads(catalog, usage);
    let additional_wildcard_reads = catalog_wildcard_reads(catalog, &write_only_reads);
    for table in catalog.logical_tables() {
        if compiled.unreferenced && !used_tables.contains(&table.name) {
            findings.push(report(
                &compiled.schema_catalog_path,
                &CatalogObjectRef::Table(table.name.clone()),
                "table has no reference in the selected production SQL",
            ));
        }
        for column in &table.columns {
            let writes = written.contains(&(&table.name, &column.name));
            let reads =
                wildcard_reads.contains(&table.name) || usage.columns.contains(&column.name);
            let object = CatalogObjectRef::Column {
                table: table.name.clone(),
                column: column.name.clone(),
            };
            if compiled.unreferenced
                && !writes
                && !reads
                && !positionally_written.contains(&table.name)
            {
                findings.push(report(
                    &compiled.schema_catalog_path,
                    &object,
                    "column has no reference in the selected production SQL",
                ));
            }
            if write_only
                && writes
                && !reads
                && !additional_wildcard_reads.contains(&table.name)
                && !write_only_reads.columns.contains(&column.name)
            {
                findings.push(report(
                    &compiled.schema_catalog_path,
                    &object,
                    "column is written without a read in the selected production SQL, catalog views, or SQL routines",
                ));
            }
        }
    }
    if compiled.unreferenced {
        for kind in catalog.enums() {
            if !has_name(&usage.enums, &kind.name) {
                findings.push(report(
                    &compiled.schema_catalog_path,
                    &CatalogObjectRef::Enum(kind.name.clone()),
                    "enum has no reference in the selected production SQL",
                ));
            }
        }
        for function in catalog
            .functions()
            .filter(|function| !function.returns_trigger && !function.returns_event_trigger)
        {
            if !has_name(&usage.functions, &function.name) {
                findings.push(report(
                    &compiled.schema_catalog_path,
                    &CatalogObjectRef::Function(function.key.clone()),
                    "function has no reference in the selected production SQL",
                ));
            }
        }
    }
    Ok(findings)
}

pub(super) fn write_only_gaps(compiled: &Compiled, catalog: &SchemaCatalog) -> Vec<RuleFinding> {
    if !compiled.write_only || (catalog.migration_anchor().is_none() && !catalog.from_migrations())
    {
        return Vec::new();
    }
    let mut findings = Vec::new();
    for object in catalog.view_definition_gaps() {
        let origin = object.to_string().split_once(':').and_then(|(kind, name)| {
            catalog.view_relation(name)?;
            catalog.migration_object_location(&format!("{kind}:{name}"))
        });
        let mut finding = report(
            origin.map_or(&compiled.schema_catalog_path, |origin| &origin.file),
            &object,
            "write-only columns cannot be checked because replay could not prove this view definition",
        );
        finding.line = origin.map_or(finding.line, |origin| origin.line);
        if catalog.view_gap_needs_system_inventory(&object) {
            finding.message.push_str(
                "; regenerate the saved catalog with --search-path-schema pg_catalog to include system relation names",
            );
        }
        // Missing reads affect this rule application even when the view is outside its file scope.
        finding.target = None;
        findings.push(finding);
    }
    findings
}

fn catalog_wildcard_reads<'a>(
    catalog: &'a SchemaCatalog,
    usage: &SqlCatalogUsage,
) -> BTreeSet<&'a String> {
    usage
        .wildcard_relations
        .iter()
        .flat_map(|name| {
            catalog
                .logical_partition_tables(name)
                .map(|table| &table.name)
        })
        .collect()
}
