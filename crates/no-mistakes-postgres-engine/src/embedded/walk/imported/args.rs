//! What a helper call's arguments are, as far as the projection may know.

mod alias;
mod assigned;
mod capture_guard;
mod destructured;
mod holder_arms;
mod holder_copy;
pub(in crate::embedded::walk) mod holders;
mod literal;
mod pattern_writes;
mod shaped;
mod var_pattern;

use super::super::resolve::compose::{builder_binding_recovered, static_fragment};
use super::super::resolve::functions::provenance::RecoveredSql;
use super::super::ScopeVisitor;
use crate::embedded::helpers::{sentinel, FragmentArg, LiteralArg, SiteArg};
use crate::embedded::EmbeddedSqlKind;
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
    // Arguments evaluate in order before the call reads any of them: a
    // mutation one carries may rewrite what a sibling's snapshot already
    // recorded, and nothing connects the write to the objects the sibling
    // holds, so the call classifies only when no argument can mutate.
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
    for argument in &call.arguments {
        let expression = argument.as_expression()?;
        let arg = match unwrap_ts_wrappers(expression) {
            Expression::Identifier(ident) if is_builder(visitor, ident.name.as_str()) => {
                SiteArg::Builder
            }
            Expression::TaggedTemplateExpression(_) => {
                static_fragment(expression, visitor)?;
                fragment(visitor, expression).unwrap_or(SiteArg::Builder)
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

/// A fragment whose text is known here, given to a helper to read.
fn fragment(visitor: &ScopeVisitor<'_>, expression: &Expression<'_>) -> Option<SiteArg> {
    match unwrap_ts_wrappers(expression) {
        Expression::Identifier(ident) => named_fragment(visitor, ident.name.as_str()),
        Expression::TaggedTemplateExpression(_) => complete(RecoveredSql::literal(
            expression,
            visitor.source,
            static_fragment(expression, visitor)?,
        )),
        _ => None,
    }
}

pub(in crate::embedded::walk) fn named_fragment(
    visitor: &ScopeVisitor<'_>,
    name: &str,
) -> Option<SiteArg> {
    // A later iteration or another function may append to it first.
    if !is_builder(visitor, name) || visitor.loop_depth > 0 || visitor.append_crosses_function(name)
    {
        return None;
    }
    complete(builder_binding_recovered(name, visitor)?)
}

/// Only text already complete can be read: nothing fills a hole in here.
fn complete(sql: RecoveredSql) -> Option<SiteArg> {
    (!sentinel::contains(&sql.sql)).then(|| SiteArg::Fragment(FragmentArg(Box::new(sql))))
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
        Expression::Identifier(ident) => holders::identifier_arg(visitor, ident)?,
        Expression::StaticMemberExpression(member) => {
            value(visitor, &member.object, false)?;
            SiteArg::Scalar
        }
        // Both arms of a conditional may hold the value: only what they agree
        // on is certain. An arm is at the conditional's own depth, so object
        // literals classify exactly as the conditional itself does, and what
        // they disagree on is hidden rather than bound as a plain scalar.
        Expression::ConditionalExpression(conditional) => {
            // The test evaluates before either arm: one that writes makes
            // what the arms read unproven exactly as a writey initializer
            // does, whatever the arms agree on.
            if pattern_writes::contains_mutation(&conditional.test, visitor) {
                SiteArg::Hidden
            } else {
                let then = value(visitor, &conditional.consequent, nested)?;
                let otherwise = value(visitor, &conditional.alternate, nested)?;
                holder_arms::merge_arms(then, otherwise)
            }
        }
        Expression::ObjectExpression(object) if nested => literal::object_literal(visitor, object)?,
        Expression::ArrayExpression(array) if nested => {
            let mut items = Vec::with_capacity(array.elements.len());
            for element in &array.elements {
                items.push(held(visitor, element.as_expression()?)?);
            }
            SiteArg::Array(items)
        }
        _ => return None,
    })
}
