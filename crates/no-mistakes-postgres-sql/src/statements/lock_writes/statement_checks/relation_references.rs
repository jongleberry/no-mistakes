use crate::idents::{ident_key, object_name_identity, relation_part_key};
use sqlparser::ast::{ObjectName, Query, Visit, Visitor};
use std::{collections::BTreeMap, ops::ControlFlow};

#[derive(Default)]
struct RelationReferences(BTreeMap<String, usize>);

impl Visitor for RelationReferences {
    type Break = ();

    fn pre_visit_relation(&mut self, relation: &ObjectName) -> ControlFlow<()> {
        *self.0.entry(object_name_identity(relation)).or_default() += 1;
        ControlFlow::Continue(())
    }
}

#[derive(Clone, Copy)]
pub(super) struct LockingCte<'a> {
    pub query: &'a Query,
    pub single_reference: bool,
}

pub(super) fn locking_ctes(query: &Query) -> BTreeMap<String, LockingCte<'_>> {
    let Some(with) = query.with.as_ref().filter(|with| !with.recursive) else {
        return BTreeMap::new();
    };
    let candidates = || {
        with.cte_tables.iter().filter(|cte| {
            cte.query.with.is_none()
                && super::membership::contains_lock(&cte.query)
                && cte.alias.columns.is_empty()
        })
    };
    if candidates().next().is_none() {
        return BTreeMap::new();
    }
    let mut references = RelationReferences::default();
    let _ = query.visit(&mut references);
    candidates()
        .map(|cte| {
            let name = relation_part_key(&ident_key(&cte.alias.name));
            let single_reference = references.0.get(&name) == Some(&1);
            (
                name,
                LockingCte {
                    query: &cte.query,
                    single_reference,
                },
            )
        })
        .collect()
}
