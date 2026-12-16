use super::{apply_event, BTreeMap, LiveEntry, Path, SqlSchemaFileFacts, SqlTableSchemaEvent};
use super::{collect_file_events, ReplayEvent, ReplayEventKind};
use std::collections::BTreeSet;

pub type Applied<'a> = BTreeMap<&'a Path, BTreeSet<(usize, usize)>>;

pub(super) fn record<'a>(
    tables: &mut BTreeMap<String, LiveEntry>,
    file: &'a SqlSchemaFileFacts,
    event: &SqlTableSchemaEvent,
    applied: &mut Applied<'a>,
) {
    if apply_event(tables, event, file).is_some()
        && matches!(event, SqlTableSchemaEvent::SetSchema { .. })
    {
        applied
            .entry(&file.path)
            .or_default()
            .insert(event.position());
    }
}

// A rolled-back move sees earlier active DDL but must not change the committed catalog.
pub(super) fn rolled_back<'a>(
    tables: &BTreeMap<String, LiveEntry>,
    file: &'a SqlSchemaFileFacts,
    event: &SqlTableSchemaEvent,
    applied: &mut Applied<'a>,
) {
    let mut snapshot = tables.clone();
    let pos = event.execution_position();
    for item in super::super::temporary::active_events(file, pos) {
        match item.kind {
            ReplayEventKind::Table(event) => {
                apply_event(&mut snapshot, event, file);
            }
            ReplayEventKind::Rename {
                table,
                new,
                search_path,
            } => {
                super::create::apply_rename(
                    &mut snapshot,
                    search_path.or_else(|| file.search_path_before(item.pos)),
                    table,
                    new,
                );
            }
        }
    }
    record(&mut snapshot, file, event, applied);
}

pub(super) fn ordered(file: &SqlSchemaFileFacts) -> Vec<(ReplayEvent<'_>, bool)> {
    let mut events: Vec<_> = collect_file_events(file)
        .into_iter()
        .map(|event| (event, false))
        .collect();
    events.extend(
        file.rolled_back_table_events
            .iter()
            .filter(|(event, _)| matches!(event, SqlTableSchemaEvent::SetSchema { .. }))
            .map(|(event, _)| {
                (
                    ReplayEvent {
                        source_order: event.source_order(),
                        pos: event.execution_position(),
                        kind: ReplayEventKind::Table(event),
                    },
                    true,
                )
            }),
    );
    events.sort_by(|(l, _), (r, _)| {
        let l_unk = l.source_order.first() == Some(&usize::MAX);
        let r_unk = r.source_order.first() == Some(&usize::MAX);
        if !l_unk && !r_unk {
            l.source_order.cmp(r.source_order).then(l.pos.cmp(&r.pos))
        } else {
            l.pos.cmp(&r.pos).then(l.source_order.cmp(r.source_order))
        }
    });
    events
}
