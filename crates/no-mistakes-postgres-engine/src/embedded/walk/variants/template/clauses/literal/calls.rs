//! Calls whose result is known text: a join of a known list, or a same-file
//! helper that returns literals.
use super::super::super::super::super::{frozen_alias, imported, ScopeVisitor};
use super::super::super::super::{limit, Recovered};
use super::super::known_helper_args;
use super::{lists, text};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};

pub(super) fn clause(
    visitor: &ScopeVisitor<'_>,
    expr: &Expression<'_>,
    call: &CallExpression<'_>,
    line: u32,
    constraints: &[(u64, u32)],
) -> Option<Vec<Recovered>> {
    if let Some(values) = lists::joined(visitor, expr, call, constraints) {
        return Some(values);
    }
    if let Some(sql) = visitor.closed_join(call) {
        return text(visitor, expr, sql, line);
    }
    if let Some(values) = visitor.subset_join(expr) {
        return limit::bounded(values);
    }
    let Expression::Identifier(callee) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    let name = callee.name.as_str();
    if call.optional || visitor.shadowed_locally(name) {
        return None;
    }
    if visitor.imported_names.contains(name) {
        return frozen_alias::call_hole(visitor, call, name);
    }
    let args = known_helper_args(&visitor.functions, name, || {
        imported::clause_args(visitor, call)
    })?;
    let strings = visitor.functions.identifier_clauses(name, &args)?;
    let mut values = Vec::new();
    for sql in strings {
        values.extend(text(visitor, expr, sql, line)?);
    }
    limit::bounded(values)
}
