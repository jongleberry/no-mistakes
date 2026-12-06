use super::{RelationKey, SchemaState};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default)]
pub(in crate::schema_state::replay) struct OccupiedIndexNames {
    by_schema: BTreeMap<String, BTreeSet<String>>,
}

impl OccupiedIndexNames {
    pub(super) fn allocate(
        &mut self,
        state: &SchemaState,
        owner: &RelationKey,
        columns: Option<&str>,
        label: &str,
        constraint_backed: bool,
    ) -> String {
        let occupied = self
            .by_schema
            .entry(owner.0.clone())
            .or_insert_with(|| schema_namespace(state, &owner.0));
        let relation = &state.relations[owner];
        let name = super::super::super::super::names::allocate_generated_name(
            &owner.1,
            columns,
            label,
            |candidate| {
                occupied.contains(candidate)
                    || (constraint_backed
                        && super::super::super::super::apply_constraints::constraint_name_taken(
                            relation, candidate,
                        ))
            },
        );
        occupied.insert(name.clone());
        name
    }
}

fn schema_namespace(state: &SchemaState, schema: &str) -> BTreeSet<String> {
    let first = (schema.to_owned(), String::new());
    let mut occupied = BTreeSet::new();
    for ((_, name), relation) in state
        .relations
        .range(first.clone()..)
        .take_while(|((candidate, _), _)| candidate == schema)
    {
        occupied.insert(name.clone());
        occupied.extend(relation.indexes.keys().cloned());
    }
    occupied.extend(
        state
            .sequences
            .range(first..)
            .take_while(|((candidate, _), _)| candidate == schema)
            .map(|((_, name), _)| name.clone()),
    );
    occupied
}
