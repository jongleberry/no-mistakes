use super::{RelationKey, SchemaState};
use std::collections::{BTreeMap, BTreeSet};

pub(in crate::schema_state::replay) struct OccupiedIndexNames<'a> {
    views: &'a BTreeSet<(String, String)>,
    by_schema: BTreeMap<String, BTreeSet<String>>,
}

impl<'a> OccupiedIndexNames<'a> {
    pub(in crate::schema_state::replay) fn new(views: &'a BTreeSet<(String, String)>) -> Self {
        Self {
            views,
            by_schema: BTreeMap::new(),
        }
    }

    pub(super) fn allocate(
        &mut self,
        state: &SchemaState,
        owner: &RelationKey,
        columns: Option<&str>,
        label: &str,
        constraint_backed: bool,
    ) -> String {
        let views = self.views;
        let occupied = self
            .by_schema
            .entry(owner.0.clone())
            .or_insert_with(|| schema_namespace(state, views, &owner.0));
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

fn schema_namespace(
    state: &SchemaState,
    views: &BTreeSet<(String, String)>,
    schema: &str,
) -> BTreeSet<String> {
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
        views
            .range(first.clone()..)
            .take_while(|(candidate, _)| candidate == schema)
            .map(|(_, name)| name.clone()),
    );
    occupied.extend(
        state
            .sequences
            .range(first..)
            .take_while(|((candidate, _), _)| candidate == schema)
            .map(|((_, name), _)| name.clone()),
    );
    occupied
}
