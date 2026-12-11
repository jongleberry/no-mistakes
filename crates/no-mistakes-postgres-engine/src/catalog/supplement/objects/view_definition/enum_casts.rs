use no_mistakes_postgres_sql::{erased_visit_mut::VisitMutErased, SchemaState};
use sqlparser::ast::{Expr, Query, Select, SetExpr, Statement, VisitorMut};
use std::collections::BTreeSet;
use std::ops::ControlFlow;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) enum LiteralType {
    Enum(String, String),
    Text,
    Varchar,
}

mod bindings;
mod casts;
mod column_types;
mod operands;
mod using;

use bindings::ScopedBindings;
use casts::{literal_cast, remove_cast};
use operands::comparison_evidence;

pub(super) fn strip_contextual(
    exact: &mut [Statement],
    stripped: &mut [Statement],
    schema: &str,
    state: &SchemaState,
    cte_names: &BTreeSet<String>,
) -> BTreeSet<LiteralType> {
    let bindings = ScopedBindings::collect(stripped, schema, state, cte_names);
    let mut found = strip(stripped, schema, state, &bindings, false);
    // Text coercion is independent of the asymmetric enum comparison.
    if found.remove(&LiteralType::Text) {
        strip(exact, schema, state, &bindings, true);
    }
    found
}

fn strip(
    statements: &mut [Statement],
    schema: &str,
    state: &SchemaState,
    bindings: &ScopedBindings,
    text_only: bool,
) -> BTreeSet<LiteralType> {
    let mut strip = StripCasts {
        schema,
        state,
        bindings,
        text_only,
        next_select: 0,
        select_stack: Vec::new(),
        contexts: Vec::new(),
        query_simple: Vec::new(),
        found: BTreeSet::new(),
    };
    for statement in statements {
        let _: ControlFlow<()> = statement.visit_mut_erased(&mut strip);
    }
    strip.found
}

struct StripCasts<'a> {
    schema: &'a str,
    state: &'a SchemaState,
    bindings: &'a ScopedBindings,
    text_only: bool,
    next_select: usize,
    select_stack: Vec<usize>,
    contexts: Vec<BTreeSet<LiteralType>>,
    query_simple: Vec<bool>,
    found: BTreeSet<LiteralType>,
}

impl VisitorMut for StripCasts<'_> {
    type Break = ();

    fn pre_visit_query(&mut self, query: &mut Query) -> ControlFlow<()> {
        self.query_simple
            .push(matches!(query.body.as_ref(), SetExpr::Select(_)));
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _query: &mut Query) -> ControlFlow<()> {
        if self.query_simple.pop().unwrap_or(false) {
            self.select_stack.pop();
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_select(&mut self, _select: &mut Select) -> ControlFlow<()> {
        self.select_stack.push(self.next_select);
        self.next_select += 1;
        ControlFlow::Continue(())
    }

    fn post_visit_select(&mut self, _select: &mut Select) -> ControlFlow<()> {
        if !self.query_simple.last().copied().unwrap_or(false) {
            self.select_stack.pop();
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expr: &mut Expr) -> ControlFlow<()> {
        let outer = self.contexts.last().cloned().unwrap_or_default();
        if let Some(target) = literal_cast(expr, self.schema, self.state) {
            if (!self.text_only || target == LiteralType::Text) && outer.contains(&target) {
                self.found.insert(target);
                remove_cast(expr);
            }
        }
        let mut current = if matches!(expr, Expr::Nested(_)) {
            outer
        } else {
            BTreeSet::new()
        };
        let (comparison_types, removed_text_cast) =
            comparison_evidence(expr, self.bindings, &self.select_stack, self.state);
        if removed_text_cast {
            self.found.insert(LiteralType::Text);
        }
        current.extend(comparison_types);
        self.contexts.push(current);
        ControlFlow::Continue(())
    }

    fn post_visit_expr(&mut self, _: &mut Expr) -> ControlFlow<()> {
        self.contexts.pop();
        ControlFlow::Continue(())
    }
}

#[cfg(test)]
mod coverage_tests;
