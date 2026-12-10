use super::{dynamic, trigger_locks, TriggerSource};
use crate::types::SqlSchemaFileFacts;
use std::collections::{BTreeMap, BTreeSet};

pub(super) mod conditional;
mod merge;
use merge::{clear_execute_wrapper, merge, scope_nested, SearchPathLogs};

/// Merge the already discovered routine body SQL and static EXECUTE SQL.
pub(super) fn append(
    sql: &str,
    facts: &mut SqlSchemaFileFacts,
    search_path_ops: &mut Vec<super::table_events::SearchPathOp>,
    trigger: TriggerSource<'_>,
) {
    let mut ddl_ops = facts
        .ddl_projection
        .as_ref()
        .map(|_| search_path_ops.clone());
    let mut dynamic_search_path = false;
    let bodies = dynamic::schema_bodies(sql);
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
    if bodies.iter().any(|source| source.stored_routine) {
        facts.ddl_projection = Some(Box::new(facts.clone()));
        ddl_ops.get_or_insert_with(|| search_path_ops.clone());
    }
    let call_owners: BTreeMap<_, _> = bodies
        .iter()
        .filter_map(|source| {
            source
                .call_range
                .map(|range| (source.source_order.clone(), range))
        })
        .collect();
    let mut do_bounds = merge::DoBounds::new();
    for mut source in bodies {
        merge::record_do_bound(&mut do_bounds, sql, &source);
        source.trigger_function |= trigger.enabled && !source.stored_routine;
        let owned = (!source.query_payload)
            .then(|| call_owners.get(&source.source_order).copied())
            .flatten();
        dynamic_search_path |= append_one(
            sql,
            facts,
            source,
            true,
            owned,
            trigger,
            SearchPathLogs {
                main: search_path_ops,
                ddl: &mut ddl_ops,
            },
        );
    }
    // Peeled DO bodies already contribute direct SQL. Project their missing cursor/FOR queries and trigger expressions.
    for mut source in dynamic::peeled_schema_bodies(sql)
        .into_iter()
        .filter(|source| trigger.enabled || source.query_payload)
    {
        if !source.query_payload {
            let line_at = |offset| trigger.line_at(source.source_origin(offset));
            let scoped = TriggerSource {
                enabled: true,
                mapped_line: Some(&line_at),
                ..Default::default()
            };
            let lines =
                trigger_locks::value_lines(&source.sql, source.starts_in_declarations, scoped);
            facts.trigger_row_lock_lines.extend(lines);
            continue;
        }
        source.trigger_function |= trigger.enabled;
        if let Some((start, end)) = source.call_range.and_then(|range| range.physical) {
            facts.function_calls.retain(|call| {
                let position = (call.line, call.column);
                position < start || position >= end
            });
        }
        dynamic_search_path |= append_one(
            sql,
            facts,
            source,
            true,
            None,
            trigger,
            SearchPathLogs {
                main: search_path_ops,
                ddl: &mut ddl_ops,
            },
        );
    }
    for mut source in dynamic::extract(sql) {
        source.trigger_function |= trigger.enabled && !source.stored_routine;
        // A peeled DO body can leave an opaque PL/pgSQL EXECUTE wrapper marker.
        // The exact statement path proves that the static expression was projected.
        clear_execute_wrapper(facts, &source);
        if !source.stored_routine {
            if let Some(ddl) = &mut facts.ddl_projection {
                clear_execute_wrapper(ddl, &source);
            }
        }
        dynamic_search_path |= append_one(
            sql,
            facts,
            source,
            false,
            None,
            trigger,
            SearchPathLogs {
                main: search_path_ops,
                ddl: &mut ddl_ops,
            },
        );
    }
    if dynamic_search_path {
        merge::wrap_implicit_do_tx(&do_bounds, search_path_ops, ddl_ops.as_mut());
        super::table_events::reapply_search_path(search_path_ops, trigger.initial_namespace, facts);
        if let (Some(ddl), Some(ops)) = (&mut facts.ddl_projection, &mut ddl_ops) {
            super::table_events::reapply_search_path(ops, trigger.initial_namespace, ddl);
        }
    }
}

fn append_one(
    sql: &str,
    facts: &mut SqlSchemaFileFacts,
    mut source: dynamic::DynamicSql,
    body: bool,
    owned_calls: Option<dynamic::CallRange>,
    parent: TriggerSource<'_>,
    logs: merge::SearchPathLogs<'_>,
) -> bool {
    let line_at = |offset| parent.line_at(source.source_origin(offset));
    let outer_pos = source.outer_position(sql);
    let exec_pos = source.execution_position(sql);
    let initial_namespace = (!source.stored_routine)
        .then(|| facts.search_path_before(exec_pos))
        .flatten();
    let scoped = TriggerSource {
        enabled: source.trigger_function,
        nested: true,
        mapped_line: Some(&line_at),
        initial_namespace,
    };
    let (mut nested, mut nested_ops) =
        super::body_facts_with_ops(&source.sql, body, scoped, source.starts_in_declarations);
    if let (Some(range), Some(body_start)) = (owned_calls, source.body_start) {
        nested.function_calls.retain(|call| {
            dynamic::location_offset(&source.sql, call.line as u64, call.column as u64).is_none_or(
                |at| {
                    let position = body_start + at;
                    position < range.start || position >= range.end
                },
            )
        });
    }
    merge::record_direct_server(&mut nested, source.direct_server_event.take());
    scope_nested(&mut nested, &source, body);
    dynamic::remap_fact_lines(&mut nested, &source);
    let keep_search_path = !source.stored_routine && source.executed && !source.query_payload;
    dynamic::remap_search_path_positions(
        &mut nested,
        &source,
        outer_pos,
        exec_pos,
        keep_search_path,
    );
    let added = keep_search_path && !nested_ops.is_empty();
    if added {
        super::table_events::remap_search_path_ops(&mut nested_ops, &source, outer_pos, exec_pos);
        if let Some(ops) = logs.ddl.as_mut() {
            ops.extend(nested_ops.iter().cloned());
        }
        logs.main.extend(nested_ops);
    }
    if !source.stored_routine {
        if facts.ddl_projection.is_none() && nested.ddl_projection.is_some() {
            facts.ddl_projection = Some(Box::new(facts.clone()));
            *logs.ddl = Some(logs.main.clone());
        }
        if let Some(ddl) = &mut facts.ddl_projection {
            merge(ddl, nested.ddl_facts().clone());
        }
    }
    merge(facts, nested);
    added
}
