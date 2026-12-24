use super::{is_sql_tag, SqlTagNames};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrayExpressionElement, CallExpression, Expression, IdentifierReference, ObjectPropertyKind,
    TemplateLiteral,
};
mod collect;
mod lexical;
pub(super) use collect::collect_fragment_bindings;
pub(super) use lexical::FragmentBindings;

/// Whether a trusted SQL tag's template interpolates another SQL fragment
/// rather than a parameterized value. Such a template is spliced from
/// several pieces at runtime, so its quasi text alone is not the statement
/// that executes: the fragment's own SQL (or one of several branch
/// fragments) replaces the `sql_placeholder_N` that would otherwise stand for
/// a bind value.
pub(super) fn interpolates_sql_fragment(
    template: &TemplateLiteral<'_>,
    is_shadowed: &mut impl FnMut(&str) -> bool,
    tags: &SqlTagNames,
) -> bool {
    template
        .expressions
        .iter()
        .any(|expr| is_sql_fragment(expr, is_shadowed, tags))
}

/// Whether a call hands over an SQL fragment, itself or in an object or array.
pub(in crate::embedded) fn given_to(
    call: &CallExpression<'_>,
    is_shadowed: &mut impl FnMut(&str) -> bool,
    tags: &SqlTagNames,
) -> bool {
    let mut arguments = call.arguments.iter();
    arguments.any(|argument| {
        let given = argument.as_expression();
        given.is_some_and(|given| holds_fragment(given, is_shadowed, tags))
    })
}

fn holds_fragment(
    expr: &Expression<'_>,
    is_shadowed: &mut impl FnMut(&str) -> bool,
    tags: &SqlTagNames,
) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::ObjectExpression(object) => object.properties.iter().any(|property| {
            let value = match property {
                ObjectPropertyKind::ObjectProperty(property) => Some(&property.value),
                ObjectPropertyKind::SpreadProperty(spread) => Some(&spread.argument),
                ObjectPropertyKind::MethodProperty(_) => None,
            };
            value.is_some_and(|value| holds_fragment(value, is_shadowed, tags))
        }),
        Expression::ArrayExpression(array) => array.elements.iter().any(|element| {
            let value = match element {
                ArrayExpressionElement::SpreadElement(spread) => Some(&spread.argument),
                element => element.as_expression(),
            };
            value.is_some_and(|value| holds_fragment(value, is_shadowed, tags))
        }),
        other => is_sql_fragment(other, is_shadowed, tags),
    }
}

/// A trusted tagged template, a call on the trusted tag (`sql(...)`,
/// `sql.raw(...)`, `sql.join(...)`), a member call on another fragment
/// (`sql`…`.append(...)`), a binding known to hold one, or a conditional,
/// logical, sequence, or array expression that can evaluate to one.
pub(in crate::embedded) fn is_sql_fragment(
    expr: &Expression<'_>,
    is_shadowed: &mut impl FnMut(&str) -> bool,
    tags: &SqlTagNames,
) -> bool {
    yields_fragment(expr, is_shadowed, tags, &mut |reference, called| {
        tags.fragments.contains(reference, called)
    })
}

fn yields_fragment(
    expr: &Expression<'_>,
    is_shadowed: &mut impl FnMut(&str) -> bool,
    tags: &SqlTagNames,
    bound_fragment: &mut impl FnMut(&IdentifierReference<'_>, bool) -> bool,
) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::TaggedTemplateExpression(tagged) => is_sql_tag(&tagged.tag, is_shadowed, tags),
        Expression::CallExpression(call) => match unwrap_ts_wrappers(&call.callee) {
            Expression::StaticMemberExpression(member) => {
                is_sql_tag(&member.object, is_shadowed, tags)
                    || yields_fragment(&member.object, is_shadowed, tags, bound_fragment)
            }
            Expression::ComputedMemberExpression(member) => {
                is_sql_tag(&member.object, is_shadowed, tags)
                    || yields_fragment(&member.object, is_shadowed, tags, bound_fragment)
            }
            Expression::Identifier(ident) => {
                is_sql_tag(&call.callee, is_shadowed, tags) || bound_fragment(ident, true)
            }
            callee => is_sql_tag(callee, is_shadowed, tags),
        },
        Expression::ConditionalExpression(conditional) => {
            yields_fragment(&conditional.consequent, is_shadowed, tags, bound_fragment)
                || yields_fragment(&conditional.alternate, is_shadowed, tags, bound_fragment)
        }
        Expression::LogicalExpression(logical) => {
            yields_fragment(&logical.left, is_shadowed, tags, bound_fragment)
                || yields_fragment(&logical.right, is_shadowed, tags, bound_fragment)
        }
        Expression::SequenceExpression(sequence) => sequence
            .expressions
            .last()
            .is_some_and(|last| yields_fragment(last, is_shadowed, tags, bound_fragment)),
        Expression::ArrayExpression(array) => array.elements.iter().any(|element| match element {
            ArrayExpressionElement::SpreadElement(spread) => {
                yields_fragment(&spread.argument, is_shadowed, tags, bound_fragment)
            }
            element => element
                .as_expression()
                .is_some_and(|expr| yields_fragment(expr, is_shadowed, tags, bound_fragment)),
        }),
        Expression::Identifier(ident) => bound_fragment(ident, false),
        _ => false,
    }
}
