use super::{parse_postgres_expression, snapshot::SnapshotIndex};
pub use no_mistakes_postgres_sql::bound_expr::{canonical_bound_expr, conjuncts_of};
use no_mistakes_postgres_sql::erased_visit_fn::visit_expressions;
use no_mistakes_postgres_sql::parse_postgres_sql;
use sqlparser::ast::{Expr, Statement, Value};
use std::ops::ControlFlow;

/// Prepared catalog key evidence shared by bounded proofs and schema policies.
#[derive(Debug, Clone)]
pub struct BoundedUniqueIndex {
    pub name: String,
    pub keys: Vec<Expr>,
    pub predicate: Vec<Expr>,
    /// Key expressions remain evidence for schema policies even when
    /// predicate implication requires the original comparison operator.
    pub requires_operator_identity: bool,
    pub nulls_not_distinct: bool,
}

pub(super) fn from_snapshot(name: &str, index: &SnapshotIndex) -> Option<BoundedUniqueIndex> {
    let supported = (index.unique || index.primary)
        && (index.static_uniqueness || (index.valid && index.ready && index.live.unwrap_or(true)))
        && index.immediate.unwrap_or(true)
        && index.access_method.eq_ignore_ascii_case("btree")
        && index
            .keys
            .iter()
            .all(|key| key.ordering_supported.unwrap_or(true));
    if !supported || index.keys.is_empty() {
        return None;
    }
    let keys = index
        .keys
        .iter()
        .map(|key| {
            let expr = parse_postgres_expression(&key.expression)?;
            (!contains_placeholder(&expr)).then(|| canonical_bound_expr(&expr))
        })
        .collect::<Option<Vec<_>>>()?;
    let predicate = match index.predicate.as_deref() {
        Some(text) => {
            let expr = parse_postgres_expression(text)?;
            if contains_placeholder(&expr) {
                return None;
            }
            Some(canonical_bound_expr(&expr))
        }
        None => None,
    };
    let mut conjuncts = Vec::new();
    if let Some(predicate) = predicate {
        conjuncts_of(&predicate, &mut conjuncts);
    }
    let nulls_not_distinct = nulls_not_distinct(&index.definition);
    // The existing plain-key path already covers these indexes without extra AST evidence.
    if conjuncts.is_empty()
        && !nulls_not_distinct
        && index
            .keys
            .iter()
            .all(|key| super::names::plain_column(&key.expression).is_some())
    {
        return None;
    }
    Some(BoundedUniqueIndex {
        name: name.to_string(),
        keys,
        predicate: conjuncts,
        requires_operator_identity: index.predicate_requires_operator_identity,
        nulls_not_distinct,
    })
}

pub(super) fn nulls_not_distinct(definition: &str) -> bool {
    parse_postgres_sql(definition)
        .ok()
        .and_then(|statements| statements.into_iter().next())
        .is_some_and(|statement| {
            matches!(statement, Statement::CreateIndex(index) if index.nulls_distinct == Some(false))
        })
}

fn contains_placeholder(expr: &Expr) -> bool {
    visit_expressions(expr, |child| {
        if matches!(child, Expr::Value(value) if matches!(value.value, Value::Placeholder(_))) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    })
    .is_break()
}
