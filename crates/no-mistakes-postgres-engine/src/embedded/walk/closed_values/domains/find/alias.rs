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
    match (unwrap_ts_wrappers(&b.left), unwrap_ts_wrappers(&b.right)) {
        (_, Expression::Identifier(id)) if id.name != param.name => Some(id.name.as_str()),
        (Expression::Identifier(id), _) if id.name != param.name => Some(id.name.as_str()),
        _ => None,
    }
}

impl ScopeVisitor<'_> {
    /// Where the guard proves the row, the key equals this field of the found
    /// row, member by member. A declared union keeps only the row values it
    /// admits; reads the guard does not dominate continue to use the declared
    /// domain underneath. `range` is what the guard covers: what follows an
    /// early exit in its block, or the body of `if (row)`.
    pub(super) fn bind_key_alias(
        &mut self,
        call: &CallExpression<'_>,
        id: &BindingIdentifier<'_>,
        rows: &Arc<Rows>,
        field: &str,
        range: std::ops::Range<u32>,
    ) -> Option<Arc<Rows>> {
        let key = key_name(call)?;
        let scope = self.domain_scope(key)?;
        let rows = self.filter_key_rows(scope, key, rows, field, call.span.start);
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
                after: range.start,
                until: range.end,
            },
        );
        Some(rows)
    }

    fn filter_key_rows(
        &self,
        scope: usize,
        key: &str,
        rows: &Arc<Rows>,
        field: &str,
        position: u32,
    ) -> Arc<Rows> {
        if rows.count != rows.items.len()
            || rows
                .items
                .iter()
                .any(|row| row.deferred.contains_key(field))
        {
            return rows.clone();
        }
        let Some(active) = self
            .active_domain(scope, key, position)
            .filter(|domain| domain.rows.count == domain.rows.items.len())
        else {
            return rows.clone();
        };
        let key_field = active.field.as_deref().unwrap_or("");
        if active.rows.opaque_fields.contains_key(key_field) {
            return rows.clone();
        }
        let Some(guarded) = self.guarded_rows(active) else {
            return rows.clone();
        };
        if guarded
            .iter()
            .any(|row| row.deferred.contains_key(key_field) || !row.contains_key(key_field))
        {
            return rows.clone();
        }
        let allowed = guarded
            .into_iter()
            .filter_map(|row| row.get(key_field).map(String::as_str))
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
        Arc::new(rows.filtered(items))
    }
}
