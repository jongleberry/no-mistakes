use super::super::imports::literal_require_binding;
use super::super::{shared, Ctx, ImportBinding};
use super::static_members::member_chain;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use anyhow::Result;
use oxc_ast::ast::{ArrayExpressionElement, Expression, StaticMemberExpression};
use oxc_span::GetSpan;
use std::collections::BTreeSet;

mod imports;
mod static_objects;
use imports::resolve_imported_pattern;
use static_objects::static_local_member;

/// Resolve Vitest `include` / `exclude` patterns, expanding static local and imported
/// array spreads while skipping opaque spreads such as `...configDefaults.exclude`.
pub(super) fn resolve_pattern_array(
    value: &Expression<'_>,
    ctx: &mut Ctx<'_, '_>,
    name: &str,
) -> Result<Vec<String>> {
    resolve_pattern_expr(value, ctx, name, false)?
        .ok_or_else(|| anyhow::anyhow!("expected string literal or string array for {name}"))
}

fn resolve_pattern_expr(
    expression: &Expression<'_>,
    ctx: &mut Ctx<'_, '_>,
    name: &str,
    in_spread: bool,
) -> Result<Option<Vec<String>>> {
    let unwrapped = unwrap_ts_wrappers(expression);
    if !in_spread {
        if let Some(value) = shared::optional_string(unwrapped, ctx.source) {
            return Ok(Some(vec![value]));
        }
    }
    match unwrapped {
        Expression::ArrayExpression(array) => {
            let mut values = Vec::new();
            for element in &array.elements {
                match element {
                    ArrayExpressionElement::Elision(_) => {}
                    ArrayExpressionElement::SpreadElement(spread) => {
                        if let Some(expanded) =
                            resolve_pattern_expr(&spread.argument, ctx, name, true)?
                        {
                            values.extend(expanded);
                        }
                    }
                    other => {
                        if let Some(elem) = other.as_expression() {
                            if let Some(value) = resolve_element_string(elem, ctx) {
                                values.push(value);
                            } else if in_spread {
                                return Ok(None);
                            } else {
                                anyhow::bail!("expected string literal array entries for {name}");
                            }
                        }
                    }
                }
            }
            Ok(Some(values))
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

fn resolve_element_string(expression: &Expression<'_>, ctx: &Ctx<'_, '_>) -> Option<String> {
    let mut cursor = unwrap_ts_wrappers(expression);
    let mut seen = BTreeSet::new();
    while let Expression::Identifier(identifier) = cursor {
        let ident = identifier.name.as_str();
        if ctx.reassigned.contains(ident) || !seen.insert(ident.to_string()) {
            return None;
        }
        let bound = ctx.bindings.get(ident).copied()?;
        cursor = unwrap_ts_wrappers(bound);
    }
    shared::optional_string(cursor, ctx.source)
}

fn resolve_identifier_pattern(
    ident: &str,
    ctx: &mut Ctx<'_, '_>,
    name: &str,
    in_spread: bool,
) -> Result<Option<Vec<String>>> {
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
) -> Result<Option<Vec<String>>> {
    let Some((root, chain)) = member_chain(member) else {
        return Ok(None);
    };
    if ctx.reassigned.contains(&root) {
        return Ok(None);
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
