use super::{resolve, RelationKey, SchemaState};
use crate::erased_visit_fn::visit_expressions;
use crate::schema_state::regclass::{reference, Reference};
use sqlparser::ast::Query;
use std::collections::BTreeSet;
use std::ops::ControlFlow;

pub(in crate::schema_state::replay::auxiliary) fn uses_search_path(query: &Query) -> bool {
    visit_expressions(query, |node| match reference(node) {
        Some(Reference::Name(name)) if name.schema.is_none() => ControlFlow::Break(()),
        _ => ControlFlow::Continue(()),
    })
    .is_break()
}

#[derive(Default)]
pub(super) struct Bindings {
    pub(super) bound: BTreeSet<RelationKey>,
    pub(super) unresolved: bool,
    pub(super) unqualified: bool,
}

pub(super) fn bind(state: &SchemaState, query: &Query) -> Bindings {
    let mut bindings = Bindings::default();
    let _: ControlFlow<()> = visit_expressions(query, |node| {
        match reference(node) {
            Some(Reference::Name(name)) => {
                if let Some(key) = resolve::relation_key(state, &name) {
                    bindings.bound.insert(key);
                    bindings.unqualified |= name.schema.is_none();
                } else {
                    bindings.unresolved = true;
                }
            }
            Some(Reference::UnresolvedLiteral) => bindings.unresolved = true,
            None => (),
        }
        ControlFlow::Continue(())
    });
    bindings
}
