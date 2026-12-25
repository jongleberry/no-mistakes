use super::super::{resolve::compose, ScopeVisitor};
use super::{combine, template, Recovered, ValueKind};
use crate::embedded::{source_positions, tags};
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{BinaryOperator, Expression};
use oxc_span::GetSpan;

pub(super) fn recover(
    visitor: &ScopeVisitor<'_>,
    expr: &Expression<'_>,
    depth: u8,
    constraints: &[(u64, u32)],
) -> Option<Vec<Recovered>> {
    if depth == 0 || visitor.head_calls_only {
        return None;
    }
    let expr = unwrap_ts_wrappers(expr);
    let line = byte_offset_to_line(visitor.source, expr.span().start as usize);
    if let Some(values) = super::super::closed_values::recover(visitor, expr) {
        return Some(values);
    }
    if let Some(values) = visitor.list_length_test(expr, line) {
        return Some(values);
    }
    match expr {
        Expression::NullLiteral(_) => Some(vec![scalar(line, ValueKind::Null)]),
        Expression::BooleanLiteral(v) => Some(vec![scalar(line, ValueKind::Boolean(v.value))]),
        Expression::Identifier(id) => {
            if let Some(values) = super::guarded::recover(visitor, expr, id) {
                return Some(values);
            }
            let binding = visitor.lookup(id.name.as_str())?;
            // The declaration's computation hit the forms limit, so reading
            // the variable reproduces that gap inside this computation.
            if binding.variants_limit {
                crate::embedded::forms_limit::note();
            }
            // A declaration's body can run after its enclosing SQL changes.
            // Only immutable primitive values have a stable captured snapshot.
            if visitor.append_crosses_function(id.name.as_str())
                && (binding.condition_key.is_none()
                    || binding.builder_identity.is_some()
                    || binding
                        .variants
                        .as_ref()
                        .is_some_and(|values| values.iter().any(|value| value.fragment)))
            {
                return None;
            }
            binding.variants.map(|values| {
                values
                    .into_iter()
                    .filter(|value| {
                        !value.choices.iter().any(|(id, arm)| {
                            constraints
                                .iter()
                                .any(|(other, choice)| id == other && arm != choice)
                        })
                    })
                    .collect()
            })
        }
        Expression::ConditionalExpression(branch) => {
            super::conditional::recover(visitor, branch, depth, constraints)
        }
        Expression::LogicalExpression(branch) => {
            super::logical::recover(visitor, branch, depth, line, constraints)
                .map(super::conditional::mark)
        }
        Expression::BinaryExpression(binary) if binary.operator == BinaryOperator::Addition => {
            combine(
                recover(visitor, &binary.left, depth - 1, constraints)?,
                recover(visitor, &binary.right, depth - 1, constraints)?,
            )
        }
        Expression::TaggedTemplateExpression(tagged)
            if tags::is_sql_tag(
                &tagged.tag,
                &mut |name| compose::tag_shadowed(name, visitor),
                visitor.functions.imported_sql_tags(),
            ) =>
        {
            recover_tagged(visitor, expr, tagged, depth, line, constraints)
        }
        Expression::TemplateLiteral(template) => literal(visitor, expr, line).or_else(|| {
            template::clauses::recover(
                visitor,
                template,
                depth,
                constraints,
                template::ClauseMode::Plain,
            )
        }),
        Expression::CallExpression(call) => {
            if let Some(recovered) = super::helper::recover(visitor, call, depth - 1, constraints) {
                recovered
            } else {
                let known = template::clauses::joined(visitor, expr, call, constraints)
                    .or_else(|| template::call(visitor, call, depth - 1, constraints));
                known.or_else(|| {
                    (!compose::contains_parameter_helper(expr, visitor))
                        .then(|| literal(visitor, expr, line))?
                })
            }
        }
        Expression::StaticMemberExpression(member) => recover_member(visitor, expr, member, line),
        _ => literal(visitor, expr, line),
    }
}
fn recover_tagged(
    visitor: &ScopeVisitor<'_>,
    expr: &Expression<'_>,
    tagged: &oxc_ast::ast::TaggedTemplateExpression<'_>,
    depth: u8,
    line: u32,
    constraints: &[(u64, u32)],
) -> Option<Vec<Recovered>> {
    let imported = visitor.functions.imported_sql_tags();
    if imported.raw(&tagged.tag) {
        let mut values = template::clauses::recover(
            visitor,
            &tagged.quasi,
            depth - 1,
            constraints,
            template::ClauseMode::RawTag,
        )?;
        values.iter_mut().for_each(|v| v.fragment = true);
        Some(values)
    } else if imported.parameterizes_all(&tagged.tag) {
        literal(visitor, expr, line)
    } else {
        template::recover(visitor, &tagged.quasi, depth - 1, constraints)
    }
}
fn scalar(line: u32, kind: ValueKind) -> Recovered {
    let mut value = Recovered::empty(line);
    value.value = kind;
    value
}
fn recover_member(
    visitor: &ScopeVisitor<'_>,
    expr: &Expression<'_>,
    member: &oxc_ast::ast::StaticMemberExpression<'_>,
    line: u32,
) -> Option<Vec<Recovered>> {
    (!member.optional && member.property.name == "text")
        .then(|| super::super::frozen_alias::member_hole(visitor, member))
        .flatten()
        .or_else(|| literal(visitor, expr, line))
}

fn literal(visitor: &ScopeVisitor<'_>, expr: &Expression<'_>, line: u32) -> Option<Vec<Recovered>> {
    let sql = compose::static_fragment(expr, visitor)?;
    let helper = compose::helper_provenance(expr, visitor).filter(|value| value.sql == sql);
    let (line, positions, origins, mut invocations) = helper.map_or_else(
        || {
            (
                line,
                source_positions::for_rendered_expression(
                    expr,
                    visitor.source,
                    expr.span().start as usize,
                    line,
                    Some(&sql),
                ),
                source_positions::origins::expression(expr, visitor.source, &sql),
                Default::default(),
            )
        },
        |value| {
            (
                value.line,
                value.positions,
                value.origins,
                value.invocations,
            )
        },
    );
    // Const splicing inlines hole text, while origin walks still count a placeholder.
    // Stamp the expression when those lengths diverge so publish cannot panic.
    let origins = if origins.len() == sql.len() {
        origins
    } else {
        vec![expr.span().start; sql.len()]
    };
    if let Expression::CallExpression(call) = expr {
        invocations.record(sql.len(), call.span.start);
    }
    let mut value = Recovered::empty(line);
    value.origins = origins;
    value.invocations = invocations;
    value.sql = sql;
    value.positions = positions;
    value.fragment = tags::fragments::is_sql_fragment(
        expr,
        &mut |name| compose::tag_shadowed(name, visitor),
        visitor.functions.imported_sql_tags(),
    );
    Some(vec![value])
}
