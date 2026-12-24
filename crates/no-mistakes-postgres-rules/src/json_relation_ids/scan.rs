mod columns;

use super::{CompiledOptions, RULE_ID};
use columns::{positional_column, runtime_column, writes_column};
use no_mistakes_postgres_engine::embedded::recovered_sql_may_write_columns;
use no_mistakes_postgres_engine::{
    AllowList, EmbeddedSqlFileFacts, SchemaCatalog, SqlStatementFileFacts,
};
use no_mistakes_postgres_sql::statements::SqlJsonWriteFact;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub fn suppress_allowed(
    allow: &AllowList,
    usage: &no_mistakes_rule_kernel::allow_usage::AllowUsage,
    table: &str,
    column: &str,
) -> bool {
    use no_mistakes_postgres_engine::CatalogObjectRef;
    let table_ref = CatalogObjectRef::Table(table.to_string());
    if column.is_empty() {
        return usage.suppress(allow.matching_objects([&table_ref]));
    }
    let column_ref = CatalogObjectRef::Column {
        table: table.to_string(),
        column: column.to_string(),
    };
    usage.suppress(allow.matching_objects([&table_ref, &column_ref]))
}

pub fn bind_allow_list(
    allow: AllowList,
    catalog: Option<&SchemaCatalog>,
    selected: &[&[SqlStatementFileFacts]],
) -> AllowList {
    if !allow.has_column_selectors() {
        return allow;
    }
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
        .flat_map(|statements| statements.iter())
        .flat_map(|statement| &statement.writes)
        .filter_map(|write| {
            let columns = write.column_keys.as_ref()?;
            let table = catalog.and_then(|catalog| catalog.proven_relation(&write.table));
            let table = table.map_or(write.table.as_str(), |table| table.name.as_str());
            Some(columns.iter().map(move |column| (table, column.as_str())))
        })
        .flatten();
    // A positional write has no column_keys. Include its declared target in
    // ambiguity checks under the generated table name, never the template.
    let runtime_columns = selected
        .iter()
        .flat_map(|statements| statements.iter())
        .flat_map(|statement| &statement.json_writes)
        .filter_map(|write| {
            runtime_column(catalog?, write).map(|name| (write.table.as_str(), name))
        });
    allow.bind_column_candidates(
        catalog_columns
            .chain(written_columns)
            .chain(runtime_columns),
    )
}

pub fn json_finding(
    file: &str,
    opts: &CompiledOptions,
    catalog: Option<&SchemaCatalog>,
    write: &SqlJsonWriteFact,
    allows: &impl Fn(&str, &str) -> bool,
) -> Option<RuleFinding> {
    if !opts.id_key_pattern.as_ref()?.is_match(&write.key) {
        return None;
    }
    let table = catalog.and_then(|catalog| catalog.proven_relation(&write.table));
    let table_name = table.map_or(write.table.as_str(), |table| table.name.as_str());
    let column = write.column.as_deref().or_else(|| {
        let index = write.column_index?;
        // A template supplies ordinals but cannot prove a foreign key on this table.
        positional_column(&table?.columns, index)
    });
    let mapped = opts.key_column_map.get(&write.key);
    // An explicit omission needs no catalog evidence. Positional writes and
    // named writes including the mapped column still need foreign-key proof.
    if mapped.is_some_and(|name| {
        !matches!(&write.written_columns,
        no_mistakes_postgres_engine::SqlWriteColumns::Named(names) if !names.contains(name))
    }) && catalog.is_some_and(|catalog| {
        catalog.is_migration_only() && catalog.has_skipped_table(&write.table)
    }) {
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
    // Keep the diagnostic target and message stable for existing advisory baselines.
    let allowed_column = column.or_else(|| runtime_column(catalog?, write));
    if allows(table_name, allowed_column.unwrap_or_default()) {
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
    Some(RuleFinding {
        causes: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message: format!(
            "{file}:{line}: key {:?} written into {location} has no same-row foreign key column; write {mapped} with a foreign key, or allow the column with a reason",
            write.key
        ),
        import: None,
        target: Some(target),
        uncovered_lines: Vec::new(),
    })
}

/// The executor calls whose SQL could not be read and may write a column.
pub fn unread_findings<'a>(
    file: &'a str,
    embedded: &'a EmbeddedSqlFileFacts,
) -> impl Iterator<Item = RuleFinding> + 'a {
    let unread = embedded.calls.iter().filter(|call| {
        call.is_unanalyzable() && recovered_sql_may_write_columns(call.sql_text.as_deref())
    });
    unread.map(move |call| {
        let line = call.line.max(1) as usize;
        RuleFinding {
            causes: Vec::new(),
            rule: RULE_ID.to_string(),
            file: file.to_string(),
            line,
            message: format!(
                "{file}:{line}: executed SQL is not statically recoverable, so an ID written into JSON cannot be ruled out; pass a SQL literal or trusted tagged template, or set unanalyzableSql: ignore"
            ),
            import: None,
            target: Some("unanalyzable".to_string()),
            uncovered_lines: Vec::new(),
        }
    })
}

#[cfg(test)]
mod tests;
