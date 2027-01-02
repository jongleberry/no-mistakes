use super::super::{finding, trigger_finding, unanalyzable_finding};
use super::history::{column_in_set, Catalogs};
use super::positional::{UnprovenWrite, WriteScan};
use no_mistakes_postgres_engine::{
    EmbeddedSqlFileFacts, SqlStatementFileFacts, SqlWriteColumns, SqlWriteFact,
};
use no_mistakes_postgres_sql::dml::writes::positional_hits;

/// An opaque tail may introduce another write even when recovered targets
/// are literal and untracked. Only an empty applicable catalog is safe.
pub fn extend_unanalyzable<'a>(
    findings: &mut impl FnMut(usize, no_mistakes_rule_kernel::finding::RuleFinding),
    file: &str,
    embedded: &EmbeddedSqlFileFacts,
    _statements: &[SqlStatementFileFacts],
    lookup: &dyn Fn(usize, usize) -> &'a Catalogs,
) {
    for (index, call) in embedded.calls.iter().enumerate() {
        let line = call.line.max(1) as usize;
        if call.is_unanalyzable()
            && no_mistakes_postgres_engine::embedded::recovered_sql_may_write_columns(
                call.sql_text.as_deref(),
            )
            && !lookup(line, 0).combined.is_empty()
        {
            findings(index, unanalyzable_finding(file, line));
        }
    }
}

pub fn extend_writes<'a>(
    file: &str,
    statements: &[SqlStatementFileFacts],
    emit: &mut super::EmitWrite<'_>,
    lookup: &dyn Fn(usize, usize) -> &'a Catalogs,
    scan: &WriteScan<'_, '_>,
) {
    for (index, statement) in statements.iter().enumerate() {
        let mut hits = Vec::new();
        let mut unproven = Vec::new();
        for (write_index, write) in statement.writes.iter().enumerate() {
            let snapshot = lookup(write.line, write.column);
            if let Some(reason) = unproven_target(snapshot, write) {
                unproven.push((write.line, write.table.clone(), write_index, reason));
            } else if let Some(pending) =
                snapshot.metadata(&snapshot.pending_generated, &write.table)
            {
                let writes_pending = match &write.columns {
                    SqlWriteColumns::Named(columns) => columns
                        .iter()
                        .enumerate()
                        .any(|(i, col)| column_in_set(write, i, col, &pending.generated)),
                    SqlWriteColumns::All => !pending.generated.is_empty(),
                    SqlWriteColumns::Positional(_) => false,
                };
                if writes_pending {
                    unproven.push((
                        write.line,
                        pending.name.clone(),
                        write_index,
                        UnprovenWrite::GuardedColumn,
                    ));
                }
            }
            let Some(meta) = snapshot.metadata(&snapshot.combined, &write.table) else {
                continue;
            };
            let columns: Vec<String> = match &write.columns {
                SqlWriteColumns::Named(columns) => columns
                    .iter()
                    .enumerate()
                    .filter(|(i, col)| column_in_set(write, *i, col, &meta.generated))
                    .map(|(_, column)| column.clone())
                    .collect(),
                SqlWriteColumns::Positional(width) => {
                    let unknown_width = width.is_none() && !write.default_values;
                    let supplies_values = unknown_width || width.is_some_and(|count| count > 0);
                    if (unknown_width || meta.column_order.is_none()) && supplies_values {
                        if !snapshot.uncertain_creation(&write.table) {
                            let reason = if meta.column_order.is_none() {
                                UnprovenWrite::Positional
                            } else {
                                UnprovenWrite::UnknownWidth
                            };
                            unproven.push((write.line, meta.name.clone(), write_index, reason));
                        }
                        Vec::new()
                    } else {
                        positional_hits(
                            &meta,
                            *width,
                            &write.positional_defaults,
                            snapshot
                                .metadata(&snapshot.trigger, &write.table)
                                .as_deref(),
                        )
                        .into_iter()
                        .map(|hit| hit.column)
                        .collect()
                    }
                }
                SqlWriteColumns::All => meta.generated.iter().cloned().collect(),
            };
            for column in columns {
                hits.push((
                    write.line,
                    write.column,
                    meta.name.clone(),
                    column,
                    write_index,
                ));
            }
        }
        hits.sort();
        hits.dedup();
        for (line, position, table, column, write_index) in hits {
            let snapshot = lookup(line, position);
            let render = if snapshot
                .metadata(&snapshot.catalog, &statement.writes[write_index].table)
                .is_some_and(|meta| {
                    let write = &statement.writes[write_index];
                    match &write.columns {
                        SqlWriteColumns::Named(columns) => {
                            columns.iter().position(|name| name == &column).map_or_else(
                                || meta.generated.contains(&column.to_ascii_lowercase()),
                                |i| column_in_set(write, i, &column, &meta.generated),
                            )
                        }
                        SqlWriteColumns::Positional(_) | SqlWriteColumns::All => {
                            meta.generated.contains(&column)
                        }
                    }
                }) {
                finding
            } else {
                trigger_finding
            };
            emit(
                statement,
                write_site(statement, write_index, &column),
                scan.source,
                render(file, line, &table, &column),
            );
        }
        super::positional::emit_unproven(emit, statement, file, &unproven, scan, index);
    }
}
fn unproven_target(snapshot: &Catalogs, write: &SqlWriteFact) -> Option<UnprovenWrite> {
    if !matches!(write.columns, SqlWriteColumns::Positional(Some(0))) && !write.default_values {
        if snapshot.pending_move(&write.table) {
            return Some(UnprovenWrite::SchemaMove);
        }
        if snapshot.uncertain_creation(&write.table) {
            return Some(UnprovenWrite::CreationNamespace);
        }
    }
    if snapshot.missing_baseline_for(write) {
        return Some(UnprovenWrite::MissingBaseline);
    }
    if snapshot.uncertain_write_target(&snapshot.combined, write)
        || snapshot.uncertain_write_target(&snapshot.pending_generated, write)
        || snapshot.has_unresolved_add_for(write)
    {
        return Some(UnprovenWrite::SearchPath);
    }
    (snapshot.unqualified_ddl_candidate(&snapshot.combined, write)
        || snapshot.unqualified_ddl_candidate(&snapshot.pending_generated, write))
    .then_some(UnprovenWrite::UnqualifiedSchema)
}

fn write_site(
    statement: &SqlStatementFileFacts,
    index: usize,
    column: &str,
) -> no_mistakes_postgres_engine::statements::SqlFactSite {
    use no_mistakes_postgres_engine::statements::SqlFactSite;
    let named = SqlFactSite::WriteColumn(index, column.to_string());
    if statement
        .variant_locations
        .as_ref()
        .is_some_and(|locations| locations.position(named.clone()).is_some())
    {
        named
    } else {
        SqlFactSite::Write(index)
    }
}

#[cfg(test)]
mod tests;
