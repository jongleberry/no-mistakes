use super::rows::has_expanded_wildcard;
use crate::erased_visit::VisitErased;
use crate::idents::ident_key;
use crate::schema_state::call_arguments::named_argument_label_addresses;
use sqlparser::ast::{Expr, FunctionArguments, Query, Visitor};
use std::{collections::BTreeSet, ops::ControlFlow};

pub(super) fn collect(query: &impl sqlparser::ast::Visit) -> Option<BTreeSet<String>> {
    let mut visitor = Columns::default();
    query
        .visit_erased(&mut visitor)
        .is_continue()
        .then_some(visitor.columns)
}

#[derive(Default)]
struct Columns {
    visited_query: bool,
    columns: BTreeSet<String>,
    argument_labels: BTreeSet<usize>,
}

impl Visitor for Columns {
    type Break = ();

    fn pre_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        if std::mem::replace(&mut self.visited_query, true) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    }

    fn pre_visit_expr(&mut self, expression: &Expr) -> ControlFlow<()> {
        if has_expanded_wildcard(expression) {
            return ControlFlow::Break(());
        }
        let ident = match expression {
            Expr::CompoundFieldAccess { .. } => return ControlFlow::Break(()),
            Expr::Identifier(ident)
                if !self
                    .argument_labels
                    .contains(&std::ptr::from_ref(expression).addr()) =>
            {
                Some(ident)
            }
            Expr::CompoundIdentifier(parts) => parts.last(),
            Expr::Function(function) => {
                if let FunctionArguments::List(args) = &function.args {
                    self.argument_labels
                        .extend(named_argument_label_addresses(&args.args));
                }
                None
            }
            _ => None,
        };
        if let Some(ident) = ident {
            self.columns.insert(ident_key(ident));
        }
        ControlFlow::Continue(())
    }
}
