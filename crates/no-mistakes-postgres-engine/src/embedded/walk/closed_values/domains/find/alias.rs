//! After a guarded find, the key it compared against equals the found row's field.
use super::super::{unwrap_ts_wrappers, Domain, Rows, ScopeVisitor};
use oxc_ast::ast::{BindingIdentifier, CallExpression, Expression};
use std::sync::Arc;

/// The identifier a find compares against: `voteTable` in `c.table === voteTable`.
pub(super) fn key_name<'a>(call: &'a CallExpression<'_>) -> Option<&'a str> {
    let Expression::ArrowFunctionExpression(f) = call.arguments.first()?.as_expression()? else {
        return None;
    };
    let Expression::BinaryExpression(b) = unwrap_ts_wrappers(f.body.as_expression()?) else {
        return None;
    };
    match &b.right {
        Expression::Identifier(id) => Some(id.name.as_str()),
        _ => None,
    }
}

impl ScopeVisitor<'_> {
    /// Past the guard the key equals this field of the found row, member by
    /// member, unless something assigns the key.
    pub(super) fn bind_key_alias(
        &mut self,
        call: &CallExpression<'_>,
        id: &BindingIdentifier<'_>,
        rows: &Arc<Rows>,
        field: &str,
        after: u32,
    ) {
        let key_scope = key_name(call)
            .filter(|key| !self.domains().reassigned.contains(*key))
            .and_then(|key| Some((key, self.domain_scope(key)?)))
            // The guard only covers what follows it in the block it sits in.
            .filter(|(_, scope)| *scope + 1 == self.scopes.len());
        let Some((key, scope)) = key_scope else {
            return;
        };
        let alias = Domain {
            id: id.span.start,
            rows: rows.clone(),
            field: Some(field.to_owned()),
            typed: false,
            after,
        };
        let depth = self.function_scopes.len();
        let domains = &mut self.literal_objects.closed.domains;
        let slot = (scope, key.to_owned());
        if domains.alias_depths.contains_key(&slot) {
            // Two finds on one key pair it with neither result alone.
            domains.alias_depths.remove(&slot);
            domains.frames[scope].remove(key);
            domains.reassigned.insert(key.to_owned());
        } else if let Some(frame) = domains.frames.get_mut(scope) {
            // A typed parameter already has its own domain: keep it.
            if !frame.contains_key(key) {
                domains.alias_depths.insert(slot, depth);
                frame.insert(key.to_owned(), alias);
            }
        }
    }
}
