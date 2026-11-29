use super::{local_relation_key, WildcardOwners};
use sqlparser::ast::{Expr, ObjectName, Query, Visit, Visitor};
use std::ops::ControlFlow;

pub(super) fn uses_local_row(filter: &Expr, owners: &WildcardOwners) -> bool {
    filter
        .visit(&mut FilterReferences {
            owners,
            query_depth: 0,
        })
        .is_break()
}

struct FilterReferences<'a> {
    owners: &'a WildcardOwners,
    query_depth: usize,
}

impl Visitor for FilterReferences<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.query_depth += 1;
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.query_depth -= 1;
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        if self.query_depth > 0 {
            return ControlFlow::Continue(());
        }
        let key = match expr {
            Expr::QualifiedWildcard(name, _) => local_relation_key(name),
            Expr::CompoundIdentifier(parts) if parts.len() >= 2 => {
                local_relation_key(&ObjectName::from(parts[..parts.len() - 1].to_vec()))
            }
            _ => return ControlFlow::Continue(()),
        };
        if self.owners.contains(&key) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }
}
