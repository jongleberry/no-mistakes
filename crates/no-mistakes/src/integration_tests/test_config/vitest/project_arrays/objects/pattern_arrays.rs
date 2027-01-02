use super::super::imports::literal_require_binding;
use super::super::{shared, Ctx, ImportBinding};
use super::static_members::member_chain;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use anyhow::Result;
use oxc_ast::ast::{ArrayExpressionElement, Expression, StaticMemberExpression};
use oxc_span::GetSpan;
use std::collections::BTreeSet;

mod element;
mod imports;
pub(super) mod sources;
mod static_objects;
use element::resolve_element_expr;
pub(super) use element::resolve_element_string;
use imports::resolve_imported_pattern;
use static_objects::default_patterns;
pub(super) use static_objects::{
    static_local_member, static_pattern_object, static_property_expression,
};

/// The patterns of one list, and whether a spread list or a computed entry was not read.
#[derive(Default)]
pub(super) struct Patterns {
    pub(super) values: Vec<String>,
    pub(super) unread_spread: bool,
    /// A name that gives the list changes after its first value, in this or another module.
    pub(super) changed: bool,
}

/// Expand static spreads. Keep the project fallback for a wholly computed entry.
pub(super) fn resolve_pattern_array(
    value: &Expression<'_>,
    ctx: &mut Ctx<'_, '_>,
    name: &str,
) -> Result<Patterns> {
    resolve_pattern_expr(value, ctx, name, false)?
        .ok_or_else(|| anyhow::anyhow!("expected string literal or string array for {name}"))
}

fn resolve_pattern_expr(
    expression: &Expression<'_>,
    ctx: &mut Ctx<'_, '_>,
    name: &str,
    in_spread: bool,
) -> Result<Option<Patterns>> {
    let unwrapped = unwrap_ts_wrappers(expression);
    if !in_spread {
        if let Some(value) = shared::optional_string(unwrapped, ctx.source) {
            return Ok(Some(Patterns {
                values: vec![value],
                ..Patterns::default()
            }));
        }
    }
    match unwrapped {
        Expression::ArrayExpression(array) => {
            let mut patterns = Patterns::default();
            for element in &array.elements {
                match element {
                    ArrayExpressionElement::Elision(_) => {}
                    ArrayExpressionElement::SpreadElement(spread) => {
                        match resolve_pattern_expr(&spread.argument, ctx, name, true)? {
                            Some(expanded) => {
                                patterns.values.extend(expanded.values);
                                patterns.unread_spread |= expanded.unread_spread;
                                patterns.changed |= expanded.changed;
                            }
                            None => patterns.unread_spread = true,
                        }
                    }
                    other => {
                        if let Some(elem) = other.as_expression() {
                            if let Some(value) = resolve_element_string(elem, ctx) {
                                patterns.values.push(value);
                            } else if name == "includeSource"
                                || (matches!(name, "include" | "exclude")
                                    && array.elements.len() > 1
                                    && !resolve_element_expr(elem, ctx)
                                        .is_some_and(Expression::is_literal))
                            {
                                // A computed entry does not hide its literal siblings.
                                patterns.unread_spread = true;
                            } else if in_spread {
                                return Ok(None);
                            } else {
                                anyhow::bail!("expected string literal array entries for {name}");
                            }
                        }
                    }
                }
            }
            Ok(Some(patterns))
        }
        Expression::Identifier(identifier) => {
            resolve_identifier_pattern(identifier.name.as_str(), ctx, name, in_spread)
        }
        Expression::StaticMemberExpression(member) => {
            resolve_member_pattern(member, ctx, name, in_spread)
        }
        _ => Ok(None),
    }
}

fn resolve_identifier_pattern(
    ident: &str,
    ctx: &mut Ctx<'_, '_>,
    name: &str,
    in_spread: bool,
) -> Result<Option<Patterns>> {
    if ctx.reassigned.contains(ident) {
        return Ok(None);
    }
    if let Some(bound) = ctx.bindings.get(ident).copied() {
        if let Some(import) = literal_require_binding(bound) {
            return resolve_imported_pattern(&import, None, ctx, name, in_spread);
        }
        let s = bound.span();
        let key = format!("pattern-binding:{}:{}:{}", ident, s.start, s.end);
        if !ctx.local_seen.insert(key.clone()) {
            return Ok(None);
        }
        let result = ctx.with_binding_scope(ident, bound, |scope_ctx| {
            resolve_pattern_expr(bound, scope_ctx, name, in_spread)
        });
        ctx.local_seen.remove(&key);
        return result;
    }
    if let Some(import) = ctx.imports.get(ident).cloned() {
        return resolve_imported_pattern(&import, None, ctx, name, in_spread);
    }
    Ok(None)
}

fn resolve_member_pattern(
    member: &StaticMemberExpression<'_>,
    ctx: &mut Ctx<'_, '_>,
    name: &str,
    in_spread: bool,
) -> Result<Option<Patterns>> {
    let Some((root, chain)) = member_chain(member) else {
        return Ok(None);
    };
    if ctx.reassigned.contains(&root) {
        return Ok(None);
    }
    if let Some(values) = default_patterns(&root, &chain, ctx) {
        return Ok(Some(Patterns {
            values,
            ..Patterns::default()
        }));
    }
    if let Some(bound) = ctx.bindings.get(&root).copied() {
        if chain.len() == 1 {
            if let Some(import) = literal_require_binding(bound) {
                return resolve_imported_pattern(&import, Some(&chain[0]), ctx, name, in_spread);
            }
        }
        let s = bound.span();
        let seen_key = format!("pattern-member:{}:{}:{}", root, s.start, s.end);
        if !ctx.object_seen.insert(seen_key.clone()) {
            return Ok(None);
        }
        let result = match static_local_member(&root, &chain, &ctx.bindings, &ctx.reassigned) {
            Some(expr) => resolve_pattern_expr(expr, ctx, name, in_spread),
            None => Ok(None),
        };
        ctx.object_seen.remove(&seen_key);
        return result;
    }
    if chain.len() == 1 {
        if let Some(import) = ctx.imports.get(&root).cloned() {
            if import.imported == "*" {
                return resolve_imported_pattern(
                    &ImportBinding {
                        source: import.source,
                        imported: chain[0].clone(),
                    },
                    None,
                    ctx,
                    name,
                    in_spread,
                );
            }
            return resolve_imported_pattern(&import, Some(&chain[0]), ctx, name, in_spread);
        }
    }
    Ok(None)
}
