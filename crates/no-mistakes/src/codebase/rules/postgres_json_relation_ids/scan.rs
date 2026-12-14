use super::{CompiledOptions, SourceStore, RULE_ID};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres::statements::{SqlFactSite, SqlJsonWriteFact};
use crate::codebase::postgres::{
    AllowList, CatalogColumn, CatalogTable, SchemaCatalog, SqlWriteColumns,
};
use crate::codebase::rules::{PostgresFindings, VariantFindingDedup};
use crate::codebase::ts_source::relative_slash_path;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub(super) fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &SourceStore,
    facts: &CheckFactMap,
    allow: AllowList,
    allows: &impl Fn(&AllowList, &str, &str) -> bool,
) -> Result<(PostgresFindings, AllowList)> {
    let catalog = (!opts.schema_catalog_path.trim().is_empty())
        .then(|| facts.postgres_schema_catalog(&opts.schema_catalog_path))
        .transpose()?;
    let mut selected = Vec::new();
    if opts.id_key_pattern.is_some() {
        for path in files {
            let rel = relative_slash_path(root, path);
            let profile = (!rel.ends_with(".sql")).then_some(&opts.embedded);
            let statements = match facts.postgres_statements(path, profile) {
                Ok(statements) => statements,
                Err(_) if profile.is_none() && facts.postgres().sql_source_not_found(path) => {
                    continue
                }
                Err(error) => return Err(error),
            };
            selected.push((path, rel, statements));
        }
    }
    let allow = if allow.has_column_selectors() {
        let catalog_columns = catalog
            .into_iter()
            .flat_map(|catalog| catalog.tables())
            .flat_map(|table| {
                table
                    .columns
                    .iter()
                    .map(|column| (table.name.as_str(), column.name.as_str()))
            });
        let written_columns = selected
            .iter()
            .flat_map(|(_, _, statements)| statements.iter())
            .flat_map(|statement| &statement.writes)
            .filter_map(|write| {
                let columns = write.column_keys.as_ref()?;
                let table = catalog.and_then(|catalog| catalog.relation(&write.table));
                let table = table.map_or(write.table.as_str(), |table| table.name.as_str());
                Some(columns.iter().map(move |column| (table, column.as_str())))
            })
            .flatten();
        // A positional write has no column_keys. Include its declared target in
        // ambiguity checks under the generated table name, never the template.
        let runtime_columns = selected
            .iter()
            .flat_map(|(_, _, statements)| statements.iter())
            .flat_map(|statement| &statement.json_writes)
            .filter_map(|write| {
                let index = write.column_index?;
                let columns = catalog?.runtime_table_columns(&write.table)?;
                Some((write.table.as_str(), positional_column(columns, index)?))
            });
        allow.bind_column_candidates(
            catalog_columns
                .chain(written_columns)
                .chain(runtime_columns),
        )
    } else {
        allow
    };
    let allowed = |table: &str, column: &str| allows(&allow, table, column);
    let mut findings = PostgresFindings::default();
    if let Some(catalog) = catalog {
        findings.extend(super::fingerprint::scan(
            opts,
            catalog,
            facts.catalog_report_path(&opts.schema_catalog_path),
            &allowed,
        ));
    }
    // Literal JSON documents give every key the same SQL token origin. Keep
    // separate key identities while still deduplicating repeated branch variants.
    let mut dedup = std::collections::BTreeMap::new();
    for (path, rel, statements) in selected {
        let source = sources.read_source_path(path)?;
        for statement in statements {
            for (index, write) in statement.json_writes.iter().enumerate() {
                if let Some(finding) = json_finding(&rel, opts, catalog, write, &allowed) {
                    dedup
                        .entry(&write.key)
                        .or_insert_with(|| VariantFindingDedup::for_root(root, sources))
                        .push(
                            &mut findings,
                            statement,
                            SqlFactSite::JsonWrite(index),
                            Some(&source),
                            finding,
                        );
                }
            }
        }
    }
    findings.sort();
    Ok((findings, allow))
}

fn json_finding(
    file: &str,
    opts: &CompiledOptions,
    catalog: Option<&SchemaCatalog>,
    write: &SqlJsonWriteFact,
    allows: &impl Fn(&str, &str) -> bool,
) -> Option<RuleFinding> {
    if !opts.id_key_pattern.as_ref()?.is_match(&write.key) {
        return None;
    }
    let table = catalog.and_then(|catalog| catalog.relation(&write.table));
    let table_name = table.map_or(write.table.as_str(), |table| table.name.as_str());
    let column = write.column.as_deref().or_else(|| {
        let index = write.column_index?;
        // A template supplies ordinals but cannot prove a foreign key on this table.
        positional_column(catalog?.relation_columns(&write.table)?, index)
    });
    let mapped = opts.key_column_map.get(&write.key);
    if mapped.is_some()
        && catalog.is_some_and(|catalog| {
            catalog.is_migration_only() && catalog.has_skipped_table(&write.table)
        })
    {
        return None;
    }
    if mapped.is_some_and(|mapped| {
        table.is_some_and(|table| {
            table
                .foreign_keys
                .iter()
                .any(|key| key.columns.contains(mapped))
                && writes_column(write, table, mapped)
        })
    }) {
        return None;
    }
    if allows(table_name, column.unwrap_or_default()) {
        return None;
    }
    let mapped = mapped.map_or("a mapped column", String::as_str);
    let line = write.line.max(1);
    // A literal key stays decidable even without a catalog/explicit column list.
    // Do not turn a missing target-column name into a silent omission.
    let location = column.map_or_else(
        || {
            write.column_index.map_or_else(
                || format!("an unresolved column of {table_name}"),
                |index| format!("positional column {} of {table_name}", index + 1),
            )
        },
        |column| format!("{table_name}.{column}"),
    );
    let target = column.map_or_else(
        || format!("table:{table_name}"),
        |column| format!("column:{table_name}.{column}"),
    );
    Some(RuleFinding { causes: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message: format!("{file}:{line}: key {:?} written into {location} has no same-row foreign key column; write {mapped} with a foreign key, or allow the column with a reason", write.key),
        import: None,
        target: Some(target), uncovered_lines: Vec::new()
    })
}

fn positional_column(columns: &[CatalogColumn], index: usize) -> Option<&str> {
    columns
        .iter()
        .find(|column| column.ordinal_position as usize == index + 1)
        .map(|column| column.name.as_str())
}

fn writes_column(write: &SqlJsonWriteFact, table: &CatalogTable, mapped: &str) -> bool {
    match &write.written_columns {
        SqlWriteColumns::Named(columns) => columns.iter().any(|column| column == mapped),
        SqlWriteColumns::Positional(Some(width)) => table.columns.iter().any(|column| {
            column.name == mapped
                && column.ordinal_position > 0
                && column.ordinal_position as usize <= *width
        }),
        _ => false,
    }
}
