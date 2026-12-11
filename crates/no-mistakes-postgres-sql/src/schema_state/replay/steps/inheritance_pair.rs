use super::{Kind, Step};
use crate::schema_state::{SchemaState, SqlSchemaTableMutation as Mutation};
use std::collections::BTreeSet;

type RelationKey = (String, String);

pub(in crate::schema_state::replay) struct ReversedInheritance {
    child: RelationKey,
    earlier_edges: Option<BTreeSet<RelationKey>>,
}

pub(in crate::schema_state::replay) fn inheritance_pair(
    state: &SchemaState,
    step: &Step<'_>,
    next: Option<&Step<'_>>,
) -> Option<ReversedInheritance> {
    let (Step::Event(add), Some(Step::Event(remove))) = (step, next) else {
        return None;
    };
    let Kind::AlterTable {
        table: child,
        mutation: Mutation::Inherit { parent },
        ..
    } = &add.kind
    else {
        return None;
    };
    let Kind::AlterTable {
        table,
        mutation: Mutation::NoInherit { parent: removed },
        ..
    } = &remove.kind
    else {
        return None;
    };
    // Adjacent top-level statements see the same parent bindings.
    if table != child
        || parent != removed
        || add.source_order.len() != 1
        || remove.source_order.len() != 1
        || add.source_order[0].checked_add(1) != Some(remove.source_order[0])
    {
        return None;
    }
    let child = (child.schema.clone()?, child.name.clone());
    Some(ReversedInheritance {
        earlier_edges: state.possible_tables.get(&child).cloned(),
        child,
    })
}

pub(in crate::schema_state::replay) fn restore_inheritance(
    state: &mut SchemaState,
    reversal: Option<ReversedInheritance>,
) {
    let Some(reversal) = reversal else {
        return;
    };
    if let Some(edges) = reversal.earlier_edges {
        state.possible_tables.insert(reversal.child, edges);
    } else {
        state.possible_tables.remove(&reversal.child);
    }
}
