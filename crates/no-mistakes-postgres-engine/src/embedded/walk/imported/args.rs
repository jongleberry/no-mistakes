//! What a helper call's arguments are, as far as the projection may know.

mod alias;
mod assigned;
mod assigned_value;
mod call_result;
mod capture_guard;
mod choice_merge;
mod conditional;
mod destructured;
pub(super) mod fixed;
mod fragment;
mod holder_arms;
mod holder_copy;
pub(in crate::embedded::walk) mod holders;
mod literal;
mod pattern_writes;
mod read_source;
mod shaped;
mod var_pattern;

use super::super::resolve::compose::static_fragment;
use super::super::ScopeVisitor;
use crate::embedded::helpers::{LiteralArg, SiteArg};
use crate::embedded::EmbeddedSqlKind;
use fragment::fragment;
pub(in crate::embedded::walk) use fragment::named_fragment;
use no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BinaryOperator, CallExpression, Expression};

/// Every argument must be a value the projection can reason about; at most one
/// may be a caller's builder. The second value is the argument whose text the
/// walk writes before the call's hole: that builder, or the only SQL literal
/// passed on its own (see [`ImportedSite::base`]).
///
/// [`ImportedSite::base`]: crate::embedded::helpers::ImportedSite::base
pub(super) fn classify<'a>(
    visitor: &ScopeVisitor<'_>,
    call: &'a CallExpression<'a>,
) -> Option<(Vec<SiteArg>, Option<&'a Expression<'a>>)> {
    // Evaluating one argument can mutate a sibling before the call.
    if call.arguments.len() > 1
        && call.arguments.iter().any(|argument| {
            argument
                .as_expression()
                .is_some_and(|expression| pattern_writes::contains_mutation(expression, visitor))
        })
    {
        return None;
    }
    let mut args = Vec::with_capacity(call.arguments.len());
    let mut builder = None;
    let mut literals = Vec::new();
    let spread_at = call
        .arguments
        .iter()
        .position(|argument| matches!(argument, oxc_ast::ast::Argument::SpreadElement(_)));
    for (index, argument) in call.arguments.iter().enumerate() {
        // A spread expands zero or more values at runtime. It is marked so the
        // helper fails closed; positional arguments after it are hidden rather
        // than rebound to the wrong parameter slot.
        if spread_at.is_some_and(|at| index >= at) {
            let spread = matches!(argument, oxc_ast::ast::Argument::SpreadElement(_));
            args.push(if spread {
                SiteArg::Spread
            } else {
                SiteArg::Hidden
            });
            continue;
        }
        let expression = argument.as_expression()?;
        let arg = match unwrap_ts_wrappers(expression) {
            Expression::Identifier(ident) if is_builder(visitor, ident.name.as_str()) => {
                SiteArg::Builder
            }
            // A fresh global Date binds as data. A shadowing constructor
            // can return a fragment instead.
            Expression::NewExpression(new)
                if new.arguments.is_empty()
                    && matches!(unwrap_ts_wrappers(&new.callee), Expression::Identifier(id)
                    if id.name == "Date" && !visitor.functions.imported_sql_tags().locally_bound(id.span.start)
                        && visitor.binding("Date").is_none()) =>
            {
                SiteArg::ProvenScalar
            }
            Expression::TaggedTemplateExpression(_) => {
                static_fragment(expression, visitor)?;
                fragment(visitor, expression).unwrap_or(SiteArg::Builder)
            }
            // Arithmetic and comparisons yield primitives. Keep the fixed same-file helper's bind
            // when another argument needs cross-module settlement.
            Expression::BinaryExpression(_)
            | Expression::UnaryExpression(_)
            | Expression::UpdateExpression(_)
                if matches!(unwrap_ts_wrappers(&call.callee), Expression::Identifier(id)
                        if visitor.functions.has_static_helper(id.name.as_str())) =>
            {
                SiteArg::ProvenScalar
            }
            _ => value(visitor, expression, true)?,
        };
        match arg {
            SiteArg::Builder if builder.replace(expression).is_some() => return None,
            SiteArg::Fragment(_) => literals.push(expression),
            _ => {}
        }
        args.push(arg);
    }
    if let Some(builder) = builder {
        let mut others = call.arguments.iter().filter_map(|arg| arg.as_expression());
        if others
            .any(|other| !std::ptr::eq(other, builder) && alias::may_hold(visitor, other, builder))
        {
            return None;
        }
    }
    if args.iter().any(SiteArg::holds_fragment) && alias::any_captured(visitor, call) {
        return None;
    }
    let base = match (builder, literals.as_slice()) {
        (None, [literal]) => Some(*literal),
        (builder, _) => builder,
    };
    Some((args, base))
}

/// A value held by an object or array argument.
fn held(visitor: &ScopeVisitor<'_>, expression: &Expression<'_>) -> Option<SiteArg> {
    fragment(visitor, expression).or_else(|| value(visitor, expression, false))
}

pub(in crate::embedded::walk) fn is_builder(visitor: &ScopeVisitor<'_>, name: &str) -> bool {
    visitor.lookup(name).is_some_and(|binding| {
        // A builder with finite alternatives still has a known value.
        binding.sql_builder
            && (binding.sql.is_some() && binding.kind != EmbeddedSqlKind::Dynamic
                || binding.variants.is_some())
    })
}

/// A non-builder value. Object and array literals nest only through `nested`,
/// but a variable with a recorded holder answers with it at any depth. A
/// builder inside one is held as a fragment to read ([`held`]).
///
/// A quoted string and a no-substitution template are the same literal. A
/// template with substitutions is not, same as a same-file template helper.
fn value(visitor: &ScopeVisitor<'_>, expression: &Expression<'_>, nested: bool) -> Option<SiteArg> {
    Some(match unwrap_ts_wrappers(expression) {
        Expression::StringLiteral(literal) => SiteArg::Literal(LiteralArg {
            text: no_mistakes_ts_facts::ast::js_literal(literal).into_owned(),
            line: byte_offset_to_line(visitor.source, literal.span.start as usize),
            origin: literal.span.start + 1,
        }),
        // Cooked text is the value a quoted string would have. An invalid
        // escape has no cooked value, so the argument is not spliced.
        Expression::TemplateLiteral(template) if template.expressions.is_empty() => {
            let text = literal::cooked_template(template)?;
            SiteArg::Literal(LiteralArg {
                text,
                line: byte_offset_to_line(visitor.source, template.span.start as usize),
                origin: template.span.start + 1,
            })
        }
        // Strict comparisons supply an unknown boolean. Keep both helper branches
        // and require the same supported operands as other scalar arguments.
        Expression::BinaryExpression(binary)
            if matches!(
                binary.operator,
                BinaryOperator::StrictEquality | BinaryOperator::StrictInequality
            ) =>
        {
            value(visitor, &binary.left, false)?;
            value(visitor, &binary.right, false)?;
            SiteArg::Scalar
        }
        Expression::NumericLiteral(_) => SiteArg::Scalar,
        Expression::BooleanLiteral(literal) => SiteArg::Bool(literal.value),
        Expression::NullLiteral(_) => SiteArg::Null,
        Expression::Identifier(ident) if ident.name == "undefined" => SiteArg::Undefined,
        Expression::Identifier(ident) => holders::identifier_arg(visitor, ident, expression)?,
        Expression::CallExpression(nested) => return call_result::value(visitor, nested),
        Expression::ChainExpression(chain) => match &chain.expression {
            oxc_ast::ast::ChainElement::StaticMemberExpression(member) => {
                return holders::member(visitor, expression, member)
            }
            _ => return None,
        },
        Expression::StaticMemberExpression(member) => {
            return holders::member(visitor, expression, member);
        }
        Expression::ConditionalExpression(conditional) => {
            conditional::value(visitor, conditional, nested)?
        }
        Expression::ObjectExpression(object) if nested => literal::object_literal(visitor, object)?,
        Expression::ArrayExpression(array) if nested => literal::array_literal(visitor, array)?,
        _ => return None,
    })
}
