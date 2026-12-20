//! After a guarded find, the key it compared against equals the found row's field.
use super::super::{unwrap_ts_wrappers, Domain, Rows, ScopeVisitor};
use crate::fx::FxHashSet;
use oxc_ast::ast::{BindingIdentifier, BindingPattern, CallExpression, Expression};
use std::sync::Arc;

/// The identifier a find compares against: `voteTable` in `c.table === voteTable`.
pub(super) fn key_name<'a>(call: &'a CallExpression<'_>) -> Option<&'a str> {
    let Expression::ArrowFunctionExpression(f) = call.arguments.first()?.as_expression()? else {
        return None;
    };
    let [param] = f.params.items.as_slice() else {
        return None;
    };
    let BindingPattern::BindingIdentifier(param) = &param.pattern else {
        return None;
    };
    let Expression::BinaryExpression(b) = unwrap_ts_wrappers(f.body.as_expression()?) else {
        return None;
    };
    match unwrap_ts_wrappers(&b.right) {
        Expression::Identifier(id) if id.name != param.name => Some(id.name.as_str()),
        _ => None,
    }
}

impl ScopeVisitor<'_> {
    /// Past the guard the key equals this field of the found row, member by
    /// member. A declared union keeps only the row values it admits; reads the
    /// guard does not dominate continue to use the declared domain underneath.
    /// The guard only covers what follows it in the block it sits in.
    pub(super) fn bind_key_alias(
        &mut self,
        call: &CallExpression<'_>,
        id: &BindingIdentifier<'_>,
        rows: &Arc<Rows>,
        field: &str,
        after: u32,
    ) -> Option<Arc<Rows>> {
        let key = key_name(call)?;
        let scope = self.domain_scope(key)?;
        let rows = self.filter_declared_rows(scope, key, rows, field);
        // Row filtering follows the declared key type even when a write keeps
        // the key itself from pairing with the row.
        if self.domains().reassigned.contains(key, call.span.start)
            || scope + 1 != self.scopes.len()
        {
            return Some(rows);
        }
        self.refine_domain(
            scope,
            key,
            Domain {
                id: id.span.start,
                rows: rows.clone(),
                field: Some(field.to_owned()),
                typed: false,
                after,
            },
        );
        Some(rows)
    }

    fn filter_declared_rows(
        &self,
        scope: usize,
        key: &str,
        rows: &Arc<Rows>,
        field: &str,
    ) -> Arc<Rows> {
        if rows.count != rows.items.len() {
            return rows.clone();
        }
        let Some(declared) = self
            .domains()
            .frames
            .get(scope)
            .and_then(|frame| frame.get(key))
            .filter(|domain| domain.rows.count == domain.rows.items.len())
        else {
            return rows.clone();
        };
        let declared_key = declared.field.as_deref().unwrap_or("");
        let allowed = self
            .guarded_rows(declared)
            .into_iter()
            .filter_map(|row| row.get(declared_key).map(String::as_str))
            .collect::<FxHashSet<_>>();
        let items = rows
            .items
            .iter()
            .filter(|row| {
                row.get(field)
                    .is_some_and(|value| allowed.contains(value.as_str()))
            })
            .cloned()
            .collect::<Vec<_>>();
        // An empty survivor set is dead code, analyzed as-if-executed: keep
        // every row rather than proving a hole the recall rules cannot support.
        if items.len() == rows.items.len() || items.is_empty() {
            return rows.clone();
        }
        Arc::new(Rows {
            count: items.len(),
            items,
        })
    }
}
