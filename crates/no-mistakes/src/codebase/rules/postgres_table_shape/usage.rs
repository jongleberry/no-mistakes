use super::{name::has_name, scan::report, Options as RuleOptions, RULE_ID};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres::{
    collect_prepared_schema_facts, compile_sql_include, CatalogObjectRef, PostgresSchemaOptions,
    RelationKind, SchemaCatalog,
};
use anyhow::{ensure, Context, Result};
use no_mistakes_postgres_sql::usage::SqlCatalogUsage;
use no_mistakes_rule_kernel::finding::RuleFinding;
use sqlparser::ast::Statement;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(super) struct Options {
    sql: PostgresSchemaOptions,
    unreferenced: bool,
    write_only: bool,
    catalog_path: String,
}

impl Options {
    pub(super) fn compile(options: &RuleOptions) -> Result<Self> {
        let active = options.report_unreferenced_objects || options.report_write_only_columns;
        if active {
            ensure!(
                !options.sql_include.is_empty(),
                "{RULE_ID} option sqlInclude: select production SQL files"
            );
            compile_sql_include(&options.sql_include)
                .context("postgres-table-shape option sqlInclude")?;
        }
        Ok(Self {
            sql: PostgresSchemaOptions {
                sql_include: options.sql_include.clone(),
            },
            unreferenced: options.report_unreferenced_objects,
            write_only: options.report_write_only_columns,
            catalog_path: options.schema_catalog_path.clone(),
        })
    }

    pub(super) fn active(&self) -> bool {
        self.unreferenced || self.write_only
    }
}

pub(super) fn collect(
    root: &Path,
    files: &[PathBuf],
    options: &Options,
    catalog: &SchemaCatalog,
    facts: &CheckFactMap,
) -> Result<Vec<RuleFinding>> {
    let selected = collect_prepared_schema_facts(root, files, &options.sql, facts)?;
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
    let used_tables: BTreeSet<_> = usage
        .relations
        .iter()
        .filter_map(|name| logical_name(catalog, name))
        .collect();
    let positionally_written: BTreeSet<_> = usage
        .positional_writes
        .iter()
        .filter_map(|name| logical_name(catalog, name))
        .collect();
    let written: BTreeSet<_> = usage
        .writes
        .iter()
        .filter_map(|(name, column)| logical_name(catalog, name).map(|table| (table, column)))
        .collect();
    let mut write_only_reads = SqlCatalogUsage::default();
    if options.write_only {
        for view in catalog.views() {
            let query = catalog.try_view_query(&view.name)?;
            write_only_reads.merge(&SqlCatalogUsage::collect(&[Statement::Query(Box::new(
                (*query).clone(),
            ))]));
        }
        for function in catalog.functions() {
            let Some(language @ ("sql" | "plpgsql")) = function.language.as_deref() else {
                continue;
            };
            let body_usage = function
                .body
                .as_deref()
                .and_then(|body| SqlCatalogUsage::body_reads(body, language == "plpgsql"))
                .with_context(|| {
                    format!(
                        "{}: could not verify column reads in function {}",
                        options.catalog_path, function.name
                    )
                })?;
            write_only_reads.merge(&body_usage);
        }
    }
    let wildcard_reads = catalog_wildcard_reads(catalog, &usage);
    let additional_wildcard_reads = catalog_wildcard_reads(catalog, &write_only_reads);
    let mut findings = Vec::new();
    for table in catalog.logical_tables() {
        if options.unreferenced && !used_tables.contains(&table.name) {
            findings.push(report(
                &options.catalog_path,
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
            if options.unreferenced
                && !writes
                && !reads
                && !positionally_written.contains(&table.name)
            {
                findings.push(report(
                    &options.catalog_path,
                    &object,
                    "column has no reference in the selected production SQL",
                ));
            }
            if options.write_only
                && writes
                && !reads
                && !additional_wildcard_reads.contains(&table.name)
                && !write_only_reads.columns.contains(&column.name)
            {
                findings.push(report(&options.catalog_path, &object, "column is written without a read in the selected production SQL, catalog views, or SQL routines"));
            }
        }
    }
    if options.unreferenced {
        for kind in catalog.enums() {
            if !has_name(&usage.enums, &kind.name) {
                findings.push(report(
                    &options.catalog_path,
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
                    &options.catalog_path,
                    &CatalogObjectRef::Function(function.key.clone()),
                    "function has no reference in the selected production SQL",
                ));
            }
        }
    }
    Ok(findings)
}

fn logical_name<'a>(catalog: &'a SchemaCatalog, name: &str) -> Option<&'a String> {
    let mut table = catalog.relation(name)?;
    for _ in 0..catalog.tables().count() {
        let parent = table.partition_of.as_deref().and_then(|p| catalog.relation(p));
        match parent {
            Some(parent) if table.relation_kind != RelationKind::PartitionedTable => table = parent,
            _ => break,
        }
    }
    Some(&table.name)
}

fn catalog_wildcard_reads<'a>(
    catalog: &'a SchemaCatalog,
    usage: &SqlCatalogUsage,
) -> BTreeSet<&'a String> {
    usage
        .wildcard_relations
        .iter()
        .filter_map(|name| logical_name(catalog, name))
        .collect()
}
