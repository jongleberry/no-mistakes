use super::super::super::{frozen_alias, imported};
use super::{combine, expression, Recovered, ScopeVisitor};
use crate::embedded::first_call_argument;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};

/// Fluent links do not spend recursion depth; nested suffix expressions do.
pub(super) fn recover(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    depth: u8,
    constraints: &[(u64, u32)],
) -> Option<Vec<Recovered>> {
    let mut links = vec![call];
    let mut base = receiver(call)?;
    while let Expression::CallExpression(inner) = unwrap_ts_wrappers(base) {
        let Some(inner_base) = receiver(inner) else {
            break;
        };
        links.push(inner);
        base = inner_base;
    }
    let mut versions = expression::recover(visitor, base, depth, constraints)?;
    if !versions.iter().all(|value| value.fragment) {
        return None;
    }
    for link in links.into_iter().rev() {
        let arg = first_call_argument(link)?;
        let Some(mut suffix) = expression::recover(visitor, arg, depth, constraints)
            .or_else(|| {
                let Expression::TemplateLiteral(template) = unwrap_ts_wrappers(arg) else {
                    return None;
                };
                super::clauses::recover(
                    visitor,
                    template,
                    depth,
                    constraints,
                    super::ClauseMode::Append,
                )
            })
            .or_else(|| super::relation_name(visitor, arg, &versions))
            .or_else(|| imported_text(visitor, arg))
        else {
            visitor.unread_link(call, arg);
            return None;
        };
        visitor.mark_append_call(&mut suffix, link);
        versions = combine(versions, suffix)?;
    }
    Some(versions)
}

/// An imported string constant leaves the hole that `query.append(TEXT)` leaves.
pub(in crate::embedded::walk::variants) fn imported_text(
    visitor: &ScopeVisitor<'_>,
    arg: &Expression<'_>,
) -> Option<Vec<Recovered>> {
    let Expression::Identifier(name) = unwrap_ts_wrappers(arg) else {
        return None;
    };
    if visitor.lookup(name.name.as_str()).is_some() {
        return None;
    }
    let hole = imported::constants::appended_identifier(visitor, name)?;
    Some(frozen_alias::hole(visitor, hole, name.span.start))
}

pub(in crate::embedded::walk) fn receiver<'a>(
    call: &'a CallExpression<'a>,
) -> Option<&'a Expression<'a>> {
    if call.optional {
        return None;
    }
    match unwrap_ts_wrappers(&call.callee) {
        Expression::StaticMemberExpression(member)
            if !member.optional && member.property.name == "append" =>
        {
            Some(&member.object)
        }
        Expression::ComputedMemberExpression(member)
            if !member.optional
                && matches!(unwrap_ts_wrappers(&member.expression), Expression::StringLiteral(name) if name.value == "append") =>
        {
            Some(&member.object)
        }
        _ => None,
    }
}
