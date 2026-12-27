use super::SqlTagNames;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, CallExpression, Expression, ObjectPropertyKind,
    TemplateLiteral,
};
mod collect;
mod lexical;
mod shared;
pub(super) use collect::collect_fragment_bindings;
pub(super) use lexical::FragmentBindings;
pub(in crate::embedded) use lexical::Read;
use lexical::{may_be_replaced, read_in_place};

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
/// Where a tag may write it into the text, so does an imported name that a
/// later spread may replace. A spread whose operand is not an array
/// literal has no arity or values the walk can prove, so it may hand one over
/// too; an array literal is no broader than the values it lists.
pub(in crate::embedded) fn given_to(
    call: &CallExpression<'_>,
    is_shadowed: &mut impl FnMut(&str) -> bool,
    tags: &SqlTagNames,
) -> bool {
    let mut arguments = call.arguments.iter();
    arguments.any(|argument| match argument {
        Argument::SpreadElement(spread) => {
            tags.writes_fragments() && spread_may_hold(&spread.argument, is_shadowed, tags)
        }
        other => other
            .as_expression()
            .is_some_and(|given| holds_fragment(given, false, is_shadowed, tags)),
    })
}

fn spread_may_hold(
    expr: &Expression<'_>,
    is_shadowed: &mut impl FnMut(&str) -> bool,
    tags: &SqlTagNames,
) -> bool {
    let Expression::ArrayExpression(array) = unwrap_ts_wrappers(expr) else {
        return true;
    };
    array.elements.iter().any(|element| match element {
        ArrayExpressionElement::SpreadElement(spread) => {
            spread_may_hold(&spread.argument, is_shadowed, tags)
        }
        element => element
            .as_expression()
            .is_some_and(|value| holds_fragment(value, false, is_shadowed, tags)),
    })
}

pub(in crate::embedded) fn holds_fragment(
    expr: &Expression<'_>,
    replaceable: bool,
    is_shadowed: &mut impl FnMut(&str) -> bool,
    tags: &SqlTagNames,
) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::ObjectExpression(object) => {
            object
                .properties
                .iter()
                .enumerate()
                .any(|(index, property)| {
                    let replaceable = replaceable || may_be_replaced(object, index);
                    let value = match property {
                        ObjectPropertyKind::ObjectProperty(property) => Some(&property.value),
                        ObjectPropertyKind::SpreadProperty(spread) => Some(&spread.argument),
                        ObjectPropertyKind::MethodProperty(_) => None,
                    };
                    value.is_some_and(|value| holds_fragment(value, replaceable, is_shadowed, tags))
                })
        }
        Expression::ArrayExpression(array) => array.elements.iter().any(|element| {
            let value = match element {
                ArrayExpressionElement::SpreadElement(spread) => Some(&spread.argument),
                element => element.as_expression(),
            };
            value.is_some_and(|value| holds_fragment(value, replaceable, is_shadowed, tags))
        }),
        other => {
            is_sql_fragment(other, is_shadowed, tags)
                || replaceable && tags.writes_fragments() && tags.fragments.is_imported(other)
                || tags.writes_fragments()
                    && Read::of(other).is_some_and(|read| tags.fragments.contains_rooted(&read))
        }
    }
}

/// A trusted tagged template, a call on the trusted tag (`sql(...)`,
/// `sql.raw(...)`, `sql.join(...)`), a member call on another fragment
/// (`sql`…`.append(...)`), a binding known to hold one, a property that an
/// object literal gave one, or a conditional, logical, sequence, or array
/// expression that can evaluate to one. A later spread may replace the property,
/// or keep it.
pub(in crate::embedded) fn is_sql_fragment(
    expr: &Expression<'_>,
    is_shadowed: &mut impl FnMut(&str) -> bool,
    tags: &SqlTagNames,
) -> bool {
    yields_fragment(expr, is_shadowed, tags, &mut |read| {
        tags.fragments.contains(read)
    })
}

// Sibling methods can splice SQL even when only one member is a trusted tag.
fn fragment_source(
    tagged: bool,
    mut expr: &Expression<'_>,
    is_shadowed: &mut impl FnMut(&str) -> bool,
    tags: &SqlTagNames,
) -> bool {
    let mut export = None;
    loop {
        match unwrap_ts_wrappers(expr) {
            Expression::Identifier(id) => {
                let name = id.name.as_str();
                return (tags.contains(name)
                    || tags.member_roots.contains(name)
                    || export
                        .is_some_and(|key| tags.member_roots.contains(&format!("{name}.{key}"))))
                    && !is_shadowed(name);
            }
            Expression::StaticMemberExpression(member) => {
                export = tagged.then(|| member.property.name.as_str());
                expr = &member.object;
            }
            // Only a tag can be produced by a factory here. Leave bind calls alone.
            Expression::CallExpression(call) if tagged => {
                export = None;
                expr = &call.callee;
            }
            Expression::ComputedMemberExpression(member) => {
                export = None;
                expr = &member.object;
            }
            _ => return false,
        }
    }
}

fn yields_fragment(
    expr: &Expression<'_>,
    is_shadowed: &mut impl FnMut(&str) -> bool,
    tags: &SqlTagNames,
    bound_fragment: &mut impl FnMut(&Read<'_, '_>) -> bool,
) -> bool {
    match unwrap_ts_wrappers(expr) {
        Expression::TaggedTemplateExpression(tagged) => {
            fragment_source(true, &tagged.tag, is_shadowed, tags)
        }
        Expression::CallExpression(call) => match unwrap_ts_wrappers(&call.callee) {
            Expression::StaticMemberExpression(member) => {
                fragment_source(false, &member.object, is_shadowed, tags)
                    || yields_fragment(&member.object, is_shadowed, tags, bound_fragment)
            }
            Expression::ComputedMemberExpression(member) => {
                fragment_source(false, &member.object, is_shadowed, tags)
                    || yields_fragment(&member.object, is_shadowed, tags, bound_fragment)
            }
            callee => {
                fragment_source(false, callee, is_shadowed, tags)
                    || Read::of(expr).is_some_and(|read| bound_fragment(&read))
            }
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
        other => match read_in_place(other) {
            Some(value) => yields_fragment(value, is_shadowed, tags, bound_fragment),
            None => Read::of(other).is_some_and(|read| bound_fragment(&read)),
        },
    }
}
