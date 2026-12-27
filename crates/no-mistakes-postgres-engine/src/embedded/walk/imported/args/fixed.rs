//! Flat bind arguments for a fixed same-file SQL helper.

use super::{unwrap_ts_wrappers, CallExpression, Expression, ScopeVisitor, SiteArg};
use crate::embedded::tags::fragments::holds_fragment;
use crate::embedded::walk::resolve::compose::tag_shadowed;

/// The general reader rejects calls that could mutate a sibling holder.
/// Retry only flat values, keeping imports for cross-module settlement.
pub(in crate::embedded::walk::imported) fn binds(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
) -> Option<Vec<SiteArg>> {
    let args = call
        .arguments
        .iter()
        .map(|arg| bind(visitor, arg.as_expression()?))
        .collect::<Option<Vec<_>>>()?;
    args.iter().any(SiteArg::holds_imported).then_some(args)
}

fn bind(visitor: &ScopeVisitor<'_>, expr: &Expression<'_>) -> Option<SiteArg> {
    let tags = visitor.functions.imported_sql_tags();
    let expr = unwrap_ts_wrappers(expr);
    match expr {
        // Either operand can be the runtime value, including a fragment.
        Expression::LogicalExpression(logical) => Some(SiteArg::Choice(vec![
            bind(visitor, &logical.left)?,
            bind(visitor, &logical.right)?,
        ])),
        Expression::AwaitExpression(wait) => bind(visitor, &wait.argument),
        Expression::TemplateLiteral(_)
        | Expression::BinaryExpression(_)
        | Expression::UnaryExpression(_) => Some(SiteArg::ProvenScalar),
        // Global constructors with plain inputs cannot forward a project
        // fragment. A local or imported constructor can return arbitrary SQL.
        Expression::NewExpression(new) => {
            let Expression::Identifier(id) = unwrap_ts_wrappers(&new.callee) else {
                return None;
            };
            (visitor.binding(id.name.as_str()).is_none()
                && plain(visitor, &new.callee)
                && plain_arguments(visitor, &new.arguments))
            .then_some(SiteArg::ProvenScalar)
        }
        Expression::CallExpression(call) if !call.optional => {
            match unwrap_ts_wrappers(&call.callee) {
                Expression::Identifier(id) if !tags.contains(id.name.as_str()) => {
                    let (args, _) = super::classify(visitor, call)?;
                    Some(SiteArg::ImportedCall {
                        local: id.name.to_string(),
                        args,
                    })
                }
                // Keep the same fragment test as fixed helper recovery.
                // Reject imported receivers and arguments that could forward SQL.
                Expression::StaticMemberExpression(member)
                    if plain(visitor, &member.object)
                        && plain_arguments(visitor, &call.arguments)
                        && !holds_fragment(
                            expr,
                            false,
                            &mut |name| tag_shadowed(name, visitor),
                            tags,
                        ) =>
                {
                    Some(SiteArg::ProvenScalar)
                }
                _ => None,
            }
        }
        _ => match super::value(visitor, expr, false)? {
            arg @ (SiteArg::Imported(_)
            | SiteArg::Literal(_)
            | SiteArg::Bool(_)
            | SiteArg::Null
            | SiteArg::Undefined) => Some(arg),
            SiteArg::Scalar if plain(visitor, expr) => Some(SiteArg::ProvenScalar),
            _ => None,
        },
    }
}

fn plain(visitor: &ScopeVisitor<'_>, expr: &Expression<'_>) -> bool {
    let mut root = unwrap_ts_wrappers(expr);
    while let Expression::StaticMemberExpression(member) = root {
        root = unwrap_ts_wrappers(&member.object);
    }
    if let Expression::Identifier(id) = root {
        let name = id.name.as_str();
        if visitor.constant_namespaces.contains(name) || visitor.imported_names.contains(name) {
            return false;
        }
    }
    matches!(
        super::value(visitor, expr, false),
        Some(
            SiteArg::Scalar
                | SiteArg::Literal(_)
                | SiteArg::Bool(_)
                | SiteArg::Null
                | SiteArg::Undefined
        )
    )
}

fn plain_arguments(visitor: &ScopeVisitor<'_>, args: &[oxc_ast::ast::Argument<'_>]) -> bool {
    args.iter()
        .all(|arg| arg.as_expression().is_some_and(|arg| plain(visitor, arg)))
}
