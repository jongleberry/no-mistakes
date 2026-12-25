use super::super::super::tags::SqlTagNames;
use super::super::super::unpublished_sql_text;
use super::functions::provenance::RecoveredSql;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BinaryOperator, CallExpression, Expression};

mod helpers;
pub(super) use helpers::tagged_sql;
use helpers::{append_argument, is_identifier};

/// Source and tag facts shared by one chain resolution.
#[derive(Clone, Copy)]
pub(super) struct ChainContext<'a> {
    pub(super) source: &'a str,
    pub(super) imported_sql_tags: &'a SqlTagNames,
}

/// Resolves a fluent `.append()` chain (or `+` composition, or a call into
/// a same-file statically-composed function) into its SQL text.
///
/// `context.imported_sql_tags` are the local names of a default import from
/// `sql-template-strings`, or of a configured named SQL tag.
/// `depth` bounds recursion so a cyclic or pathological chain fails closed
/// instead of overflowing the stack.
pub(super) fn resolve_expr(
    expr: &Expression<'_>,
    depth: u8,
    lookup: &mut impl FnMut(&CallExpression<'_>, &str, u8) -> Option<RecoveredSql>,
    is_shadowed: &mut impl FnMut(&str) -> bool,
    constant_hole: &mut impl FnMut(&Expression<'_>) -> Option<String>,
    idents: &mut impl FnMut(&str) -> Option<RecoveredSql>,
    context: ChainContext<'_>,
) -> Option<RecoveredSql> {
    let depth = depth.checked_sub(1)?;
    match unwrap_ts_wrappers(expr) {
        Expression::StringLiteral(literal) => Some(RecoveredSql::literal(
            expr,
            context.source,
            no_mistakes_ts_facts::ast::js_literal(literal).into_owned(),
        )),
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => Some(
            RecoveredSql::literal(expr, context.source, unpublished_sql_text(expr)?),
        ),
        Expression::TaggedTemplateExpression(_) => Some(RecoveredSql::literal(
            expr,
            context.source,
            tagged_sql(expr, is_shadowed, constant_hole, context.imported_sql_tags)?,
        )),
        Expression::BinaryExpression(binary) if binary.operator == BinaryOperator::Addition => {
            let mut left = resolve_expr(
                &binary.left,
                depth,
                lookup,
                is_shadowed,
                constant_hole,
                idents,
                context,
            )?;
            left.append(resolve_expr(
                &binary.right,
                depth,
                lookup,
                is_shadowed,
                constant_hole,
                idents,
                context,
            )?);
            Some(left)
        }
        Expression::CallExpression(call) => resolve_call(
            call,
            depth,
            lookup,
            is_shadowed,
            constant_hole,
            idents,
            context,
        ),
        Expression::Identifier(ident) => idents(ident.name.as_str()),
        _ => None,
    }
}

/// Recovers a verified leading statement from a fluent `.append()` chain
/// whose later composition is opaque. The caller must classify this as
/// dynamic rather than treating the returned prefix as complete SQL.
pub(super) fn resolve_dynamic_prefix(
    expr: &Expression<'_>,
    depth: u8,
    lookup: &mut impl FnMut(&CallExpression<'_>, &str, u8) -> Option<RecoveredSql>,
    is_shadowed: &mut impl FnMut(&str) -> bool,
    constant_hole: &mut impl FnMut(&Expression<'_>) -> Option<String>,
    idents: &mut impl FnMut(&str) -> Option<RecoveredSql>,
    context: ChainContext<'_>,
) -> Option<RecoveredSql> {
    let depth = depth.checked_sub(1)?;
    let Expression::CallExpression(call) = unwrap_ts_wrappers(expr) else {
        return None;
    };
    let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    if member.property.name != "append" || is_identifier(&member.object) {
        return None;
    }
    let base = resolve_expr(
        &member.object,
        depth,
        lookup,
        is_shadowed,
        constant_hole,
        idents,
        context,
    )
    .or_else(|| {
        resolve_dynamic_prefix(
            &member.object,
            depth,
            lookup,
            is_shadowed,
            constant_hole,
            idents,
            context,
        )
    })?;
    super::super::scope::has_known_leading_statement(&base.sql).then_some(base)
}

fn resolve_call(
    call: &CallExpression<'_>,
    depth: u8,
    lookup: &mut impl FnMut(&CallExpression<'_>, &str, u8) -> Option<RecoveredSql>,
    is_shadowed: &mut impl FnMut(&str) -> bool,
    constant_hole: &mut impl FnMut(&Expression<'_>) -> Option<String>,
    idents: &mut impl FnMut(&str) -> Option<RecoveredSql>,
    context: ChainContext<'_>,
) -> Option<RecoveredSql> {
    match unwrap_ts_wrappers(&call.callee) {
        Expression::StaticMemberExpression(member)
            if member.property.name == "append" && !is_identifier(&member.object) =>
        {
            let mut arguments = vec![append_argument(call)?];
            let mut receiver = &member.object;
            while let Expression::CallExpression(inner) = unwrap_ts_wrappers(receiver) {
                let Expression::StaticMemberExpression(link) = unwrap_ts_wrappers(&inner.callee)
                else {
                    break;
                };
                if link.property.name != "append" {
                    break;
                }
                arguments.push(append_argument(inner)?);
                receiver = &link.object;
            }
            if is_identifier(receiver) {
                return None;
            }
            let mut base = resolve_expr(
                receiver,
                depth,
                lookup,
                is_shadowed,
                constant_hole,
                idents,
                context,
            )?;
            for argument in arguments.into_iter().rev() {
                let appended = resolve_expr(
                    argument,
                    depth,
                    lookup,
                    is_shadowed,
                    constant_hole,
                    idents,
                    context,
                )?;
                base.append(appended);
            }
            Some(base)
        }
        Expression::Identifier(ident) => lookup(call, ident.name.as_str(), depth),
        _ => None,
    }
}
