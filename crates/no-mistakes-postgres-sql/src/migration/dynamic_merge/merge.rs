use super::super::table_events::{SearchPathOp, SearchPathOpKind};
use super::{conditional, dynamic};
use crate::types::SqlSchemaFileFacts;
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct SearchPathLogs<'a> {
    pub(super) main: &'a mut Vec<SearchPathOp>,
    pub(super) ddl: &'a mut Option<Vec<SearchPathOp>>,
}

pub(super) type DoBounds = BTreeMap<usize, ((usize, usize), (usize, usize))>;

pub(super) fn record_do_bound(bounds: &mut DoBounds, sql: &str, source: &dynamic::DynamicSql) {
    if !source.executed {
        return;
    }
    let Some(&do_ordinal) = source.source_order.first() else {
        return;
    };
    let start = source.outer_position(sql);
    let end = source.end_position(sql);
    bounds
        .entry(do_ordinal)
        .and_modify(|(min_start, max_end)| {
            *min_start = (*min_start).min(start);
            *max_end = (*max_end).max(end);
        })
        .or_insert((start, end));
}

pub(super) fn wrap_implicit_do_tx(
    bounds: &DoBounds,
    main_ops: &mut Vec<SearchPathOp>,
    ddl_ops: Option<&mut Vec<SearchPathOp>>,
) {
    let mut wrappers = Vec::new();
    for (&do_ordinal, &(start, end)) in bounds {
        if !main_ops
            .iter()
            .any(|op| op.source_order.first() == Some(&do_ordinal))
        {
            continue;
        }
        wrappers.push(SearchPathOp {
            source_order: vec![do_ordinal],
            position: start,
            kind: SearchPathOpKind::ImplicitBegin,
        });
        wrappers.push(SearchPathOp {
            source_order: vec![do_ordinal, usize::MAX],
            position: end,
            kind: SearchPathOpKind::ImplicitEnd,
        });
    }
    if wrappers.is_empty() {
        return;
    }
    if let Some(ddl) = ddl_ops {
        ddl.extend(wrappers.iter().cloned());
    }
    main_ops.extend(wrappers);
}

pub(super) fn clear_outer_wrappers(facts: &mut SqlSchemaFileFacts, bodies: &[dynamic::DynamicSql]) {
    // Each routine contributes many chunks. Clear owned wrappers in one pass,
    // rather than scanning every existing marker once per chunk.
    let wrappers: BTreeSet<_> = bodies
        .iter()
        .filter(|source| source.clear_outer_wrapper)
        .filter_map(|source| source.source_order.first().copied())
        .collect();
    facts.unanalyzable_statements.retain(|marker| {
        marker.source_order.len() != 1
            || !wrappers.contains(&marker.source_order[0])
            || !marker.head.split_whitespace().next().is_some_and(|head| {
                head.eq_ignore_ascii_case("DO") || head.eq_ignore_ascii_case("CREATE")
            })
    });
}

/// Marks what a `DO` block does beside an `EXECUTE` that may run another text.
pub(super) fn mark_beside_unread(facts: &mut SqlSchemaFileFacts, blocks: &BTreeSet<usize>) {
    if blocks.is_empty() {
        return;
    }
    for event in &mut facts.schema_events {
        let block = event.source_order.first();
        event.beside_unread |= block.is_some_and(|block| blocks.contains(block));
    }
    for statement in &mut facts.unanalyzable_statements {
        let block = statement.source_order.first();
        statement.beside_unread |= block.is_some_and(|block| blocks.contains(block));
    }
    if let Some(ddl) = &mut facts.ddl_projection {
        mark_beside_unread(ddl, blocks);
    }
}

pub(super) fn clear_execute_wrapper(facts: &mut SqlSchemaFileFacts, source: &dynamic::DynamicSql) {
    facts.unanalyzable_statements.retain(|marker| {
        let wrapper = marker.source_order == source.source_order
            || marker.source_order.len() == source.source_order.len() + 1
                && marker.source_order.starts_with(&source.source_order)
                && marker.source_order.last() == Some(&0);
        !wrapper || !execute_wrapper(&marker.head)
    });
}

fn execute_wrapper(head: &str) -> bool {
    let upper = head.to_ascii_uppercase();
    upper.starts_with("EXECUTE ") || upper.starts_with("BEGIN EXECUTE ")
}

pub(super) fn record_direct_server(
    facts: &mut SqlSchemaFileFacts,
    projected: Option<crate::schema_state::SqlSchemaEvent>,
) {
    let Some(event) = projected else {
        return;
    };
    // The server command consumed the entire SQL chunk. Replace opaque recovery
    // even if the procedural path proves the command will never execute.
    facts.schema_events.clear();
    for failure in &mut facts.unanalyzable_statements {
        failure.schema_unanalyzable = false;
    }
    facts.schema_events.push(event);
}

pub(super) fn scope_nested(
    facts: &mut SqlSchemaFileFacts,
    source: &dynamic::DynamicSql,
    body: bool,
) {
    for failure in &mut facts.unanalyzable_statements {
        failure.procedural_body = true;
    }
    if body && source.procedural_control {
        facts
            .unanalyzable_statements
            .retain(|marker| marker.source_order.len() != 1);
    }
    if !source.executed {
        facts.table_events.clear();
        if source.stored_routine || source.unreachable {
            facts.schema_events.clear();
        } else {
            conditional::record_uncertainty(&mut facts.schema_events);
        }
    }
    for event in &mut facts.schema_events {
        if source.rollbackable {
            conditional::record_possible_partition_rollback(event);
        }
        use crate::schema_state::{
            SqlSchemaAuxiliaryEvent as Auxiliary, SqlSchemaEventKind as Kind,
        };
        if !source.handler_free && matches!(event.kind, Kind::DropTable { .. }) {
            // A caught exception can restore the table and its existing definition.
            conditional::record_uncertainty(std::slice::from_mut(event));
        }
        if let Kind::Auxiliary(auxiliary) = &mut event.kind {
            if let Auxiliary::DropView { handler_free, .. } = auxiliary.as_mut() {
                *handler_free = source.executed
                    && source.handler_free
                    && (event.source_order.len() == 1 || *handler_free);
            }
        }
    }
    if let Some(ddl) = &mut facts.ddl_projection {
        scope_nested(ddl, source, body);
    }
}

pub(super) fn merge(dst: &mut SqlSchemaFileFacts, src: SqlSchemaFileFacts) {
    dst.unanalyzable_statements
        .extend(src.unanalyzable_statements);
    dst.trigger_row_lock_lines
        .extend(src.trigger_row_lock_lines);
    dst.tables.extend(src.tables);
    dst.table_events.extend(src.table_events);
    dst.rolled_back_renames.extend(src.rolled_back_renames);
    dst.rolled_back_table_events
        .extend(src.rolled_back_table_events);
    dst.search_path_changes.extend(src.search_path_changes);
    dst.schema_events.extend(src.schema_events);
    dst.indexes.extend(src.indexes);
    dst.dropped_indexes.extend(src.dropped_indexes);
    dst.dropped_tables.extend(src.dropped_tables);
    dst.foreign_keys.extend(src.foreign_keys);
    dst.add_columns.extend(src.add_columns);
    dst.unnamed_constraints.extend(src.unnamed_constraints);
    dst.statement_kinds.extend(src.statement_kinds);
    dst.setting_uses.extend(src.setting_uses);
    dst.clause_uses.extend(src.clause_uses);
    dst.function_calls.extend(src.function_calls);
    dst.not_valid_constraints.extend(src.not_valid_constraints);
    dst.validated_constraints.extend(src.validated_constraints);
    dst.declared_identifiers.extend(src.declared_identifiers);
}
