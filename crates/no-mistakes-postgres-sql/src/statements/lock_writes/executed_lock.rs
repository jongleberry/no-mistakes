use super::advisory::is_advisory_lock_name;
use super::collect_discarded_exists_with_calls;
use crate::erased_visit::VisitErased;
use crate::idents::object_name_identity;
use crate::statements::{is_zero_limited, reachable_ctes};
use sqlparser::ast::{Expr, ObjectName, Query, Statement, TableFactor, Visitor};
use sqlparser::tokenizer::TokenWithSpan;
use std::collections::BTreeSet;
use std::ops::ControlFlow;

pub(super) fn statement_executes_lock(statement: &Statement, tokens: &[TokenWithSpan]) -> bool {
    if matches!(statement, Statement::Prepare { .. }) {
        return false;
    }
    let mut executed = Vec::new();
    if crate::statements::wrappers::walk_executed(statement, &mut executed)
        != crate::statements::wrappers::ExecutedWalk::Executed
    {
        return false;
    }
    let mut visitor = ExecutedLock::default();
    for statement in executed {
        match statement {
            Statement::CreateView(view)
                if !view.materialized
                    || crate::parse::materialized_view_without_data(view, tokens) => {}
            Statement::CreateTable(table) => {
                if !table.with_data.is_some_and(|data| !data.data) {
                    if let Some(query) = table.query.as_deref() {
                        let _ = query.visit_erased(&mut visitor);
                    }
                }
            }
            _ => {
                let _ = statement.visit_erased(&mut visitor);
            }
        }
        if visitor.found {
            return true;
        }
    }
    visitor.found
}

#[derive(Default)]
struct ExecutedLock {
    found: bool,
    discarded: BTreeSet<*const Query>,
    discarded_calls: BTreeSet<*const Expr>,
    ignored: Vec<bool>,
}

impl Visitor for ExecutedLock {
    type Break = ();

    fn pre_visit_statement(&mut self, statement: &Statement) -> ControlFlow<()> {
        if !self.ignored.last().copied().unwrap_or(false) && matches!(statement, Statement::Lock(_))
        {
            self.found = true;
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_expr(&mut self, expr: &Expr) -> ControlFlow<()> {
        if !self.ignored.last().copied().unwrap_or(false) {
            collect_discarded_exists_with_calls(
                expr,
                &mut self.discarded,
                &mut self.discarded_calls,
                is_executed_lock_expr,
            );
            if is_executed_lock_expr(expr)
                && !self.discarded_calls.contains(&std::ptr::from_ref(expr))
            {
                self.found = true;
                return ControlFlow::Break(());
            }
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_table_factor(&mut self, factor: &TableFactor) -> ControlFlow<()> {
        if !self.ignored.last().copied().unwrap_or(false) {
            let name = match factor {
                TableFactor::Function { name, .. } => Some(name),
                TableFactor::Table {
                    name,
                    args: Some(_),
                    ..
                } => Some(name),
                _ => None,
            };
            if name.is_some_and(is_executed_lock_function_name) {
                self.found = true;
                return ControlFlow::Break(());
            }
        }
        ControlFlow::Continue(())
    }

    fn pre_visit_query(&mut self, query: &Query) -> ControlFlow<()> {
        let mut ignored = self.ignored.last().copied().unwrap_or(false)
            || self.discarded.contains(&std::ptr::from_ref(query));
        if !ignored {
            let zero_limit = is_zero_limited(query);
            if let Some(with) = &query.with {
                let reachable: BTreeSet<_> = reachable_ctes(query, with, zero_limit)
                    .into_iter()
                    .collect();
                self.discarded.extend(
                    with.cte_tables
                        .iter()
                        .enumerate()
                        .filter(|(index, _)| !reachable.contains(index))
                        .map(|(_, cte)| std::ptr::from_ref(cte.query.as_ref())),
                );
            }
            if zero_limit {
                let _ = query.with.visit_erased(self);
                let _ = query.limit_clause.visit_erased(self);
                let _ = query.fetch.visit_erased(self);
                ignored = true;
            }
        }
        self.ignored.push(ignored);
        if !ignored && !query.locks.is_empty() {
            self.found = true;
            return ControlFlow::Break(());
        }
        ControlFlow::Continue(())
    }

    fn post_visit_query(&mut self, _: &Query) -> ControlFlow<()> {
        self.ignored.pop();
        ControlFlow::Continue(())
    }
}

fn is_executed_lock_function_name(name: &ObjectName) -> bool {
    if is_advisory_lock_name(name) {
        return true;
    }
    let name = object_name_identity(name);
    let name = name.strip_prefix("pg_catalog.").unwrap_or(&name);
    matches!(
        name,
        "pg_advisory_unlock" | "pg_advisory_unlock_shared" | "pg_advisory_unlock_all"
    )
}

fn is_executed_lock_expr(expr: &Expr) -> bool {
    matches!(expr, Expr::Function(function) if is_executed_lock_function_name(&function.name))
}
