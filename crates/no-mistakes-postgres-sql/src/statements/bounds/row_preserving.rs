//! The select-list proof that a `LIMIT` relies on, for callers outside the bound facts.
use super::aggregate::{contains_expanding_call, contains_plain_aggregate};
use super::Scope;
use sqlparser::ast::Expr;
use std::{collections::BTreeSet, sync::Arc};

/// Whether `expr` gives one value for each input row: every call in it, outside a subquery,
/// is proven scalar, and none is an aggregate.
pub fn expression_keeps_rows(expr: &Expr, scalar_functions: Arc<BTreeSet<Vec<String>>>) -> bool {
    let scope = Scope::with_scalar_functions(None, scalar_functions);
    !contains_expanding_call(expr, &scope) && !contains_plain_aggregate(expr)
}
