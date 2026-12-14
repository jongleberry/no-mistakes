use super::{CreationNamespace, SearchPathOp};
use crate::idents::relation_suffix_key;
use crate::types::{SqlCreationNamespace, SqlSchemaFileFacts, SqlTableSchemaEvent};

pub(in crate::migration) fn reapply(
    ops: &mut [SearchPathOp],
    initial: Option<&SqlCreationNamespace>,
    facts: &mut SqlSchemaFileFacts,
) {
    ops.sort_by(|a, b| {
        a.source_order
            .cmp(&b.source_order)
            .then(a.position.cmp(&b.position))
    });
    facts
        .table_events
        .sort_by(|l, r| l.source_order().cmp(r.source_order()));
    facts.search_path_changes.clear();
    replay_stream(
        ops,
        initial,
        &mut facts.table_events,
        |event| event.source_order(),
        |op, ns| {
            facts
                .search_path_changes
                .insert(op.position, ns.at_create());
        },
        |event, updated| match event {
            SqlTableSchemaEvent::Create {
                temporary,
                explicit_temporary,
                creation_namespace,
                relation_key,
                ..
            } => {
                let create_ns = updated.unwrap_or_default();
                *temporary = *explicit_temporary
                    || (relation_suffix_key(relation_key) == relation_key
                        && create_ns.schema(None) == Some("pg_temp"));
                *creation_namespace = create_ns;
            }
            SqlTableSchemaEvent::SetSchema { search_path, .. }
            | SqlTableSchemaEvent::AddColumn { search_path, .. }
            | SqlTableSchemaEvent::DropColumn { search_path, .. }
            | SqlTableSchemaEvent::Drop { search_path, .. } => *search_path = updated,
        },
    );
    facts
        .schema_events
        .sort_by(|l, r| l.source_order.cmp(&r.source_order));
    replay_stream(
        ops,
        initial,
        &mut facts.schema_events,
        |event| event.source_order.as_slice(),
        |_, _| {},
        |event, updated| event.search_path = updated,
    );
}

fn replay_stream<T>(
    ops: &[SearchPathOp],
    initial: Option<&SqlCreationNamespace>,
    events: &mut [T],
    order: impl Fn(&T) -> &[usize],
    mut on_op: impl FnMut(&SearchPathOp, &CreationNamespace),
    mut on_event: impl FnMut(&mut T, Option<SqlCreationNamespace>),
) {
    let mut ns = CreationNamespace::from_initial(initial, false);
    let (mut op_idx, mut ev_idx) = (0, 0);
    while op_idx < ops.len() || ev_idx < events.len() {
        let take_op = match (ops.get(op_idx), events.get(ev_idx).map(&order)) {
            (Some(op), Some(ev)) => op.source_order.as_slice() <= ev,
            (Some(_), None) => true,
            (None, _) => false,
        };
        if take_op {
            let op = &ops[op_idx];
            op_idx += 1;
            if ns.apply_op(&op.kind) {
                on_op(op, &ns);
            }
        } else {
            on_event(&mut events[ev_idx], ns.active_search_path());
            ev_idx += 1;
        }
    }
}
