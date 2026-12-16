use crate::fx::FxHashSet;
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{ArrayExpressionElement, BindingPattern, Expression};

enum Source<'a> {
    Expression(&'a Expression<'a>),
    Array(Vec<Source<'a>>),
    Undefined,
    Unknown,
    UnknownPosition,
}

pub(super) struct ProjectedBinding<'a> {
    pub(super) name: String,
    pub(super) init: Option<&'a Expression<'a>>,
}

impl<'a> ProjectedBinding<'a> {
    fn new(name: String, source: Source<'a>) -> Self {
        let init = match source {
            Source::Expression(expr) => Some(expr),
            _ => None,
        };
        Self { name, init }
    }
}

#[path = "extract_held_client_destructure_assign.rs"]
mod assignment;

use super::extract_held_client_destructure_writes::{
    bound_write_names, undefined_expression, written_identifiers,
};
pub(super) use assignment::{assignment_projections, unknown_assignment_projections};

pub(super) fn binding_projections<'a>(
    pattern: &'a BindingPattern<'a>,
    init: &'a Expression<'a>,
) -> Vec<ProjectedBinding<'a>> {
    let mut out = Vec::new();
    if let BindingPattern::BindingIdentifier(id) = pattern {
        out.push(ProjectedBinding::new(
            id.name.to_string(),
            Source::Expression(init),
        ));
    } else {
        let mut mutated: Vec<String> = pattern
            .get_binding_identifiers()
            .iter()
            .map(|id| id.name.to_string())
            .collect();
        mutated.extend(bound_write_names(init, pattern));
        binding_pattern(
            pattern,
            literal_source(init, &mut FxHashSet::default()),
            &mutated,
            &mut out,
        );
    }
    out
}

fn binding_pattern<'a>(
    pattern: &'a BindingPattern<'a>,
    source: Source<'a>,
    mutated: &[String],
    out: &mut Vec<ProjectedBinding<'a>>,
) {
    match pattern {
        BindingPattern::BindingIdentifier(id) => {
            out.push(ProjectedBinding::new(id.name.to_string(), source));
        }
        BindingPattern::AssignmentPattern(default) => {
            let source = match source {
                Source::Undefined => default_source(&default.right, mutated),
                present => present,
            };
            binding_pattern(&default.left, source, mutated, out);
        }
        BindingPattern::ArrayPattern(array) => {
            let Source::Array(elements) = source else {
                invalidate_binding_pattern(pattern, out);
                return;
            };
            let mut sources = elements.into_iter();
            for (index, element) in array.elements.iter().enumerate() {
                let source = sources.next().unwrap_or(Source::Undefined);
                if matches!(source, Source::Unknown | Source::UnknownPosition) {
                    if let Some(pattern) = element.as_binding_pattern() {
                        invalidate_binding_pattern(pattern, out);
                    }
                    if matches!(source, Source::Unknown) {
                        continue;
                    }
                    for rest in array
                        .elements
                        .iter()
                        .skip(index + 1)
                        .filter_map(|element| element.as_binding_pattern())
                    {
                        invalidate_binding_pattern(rest, out);
                    }
                    break;
                }
                let Some(pattern) = element.as_binding_pattern() else {
                    continue;
                };
                binding_pattern(pattern, source, mutated, out);
            }
            if let Some(rest) = &array.rest {
                invalidate_binding_pattern(&rest.argument, out);
            }
        }
        BindingPattern::ObjectPattern(_) => invalidate_binding_pattern(pattern, out),
    }
}

fn default_source<'a>(expr: &'a Expression<'a>, mutated: &[String]) -> Source<'a> {
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(id) if !mutated.iter().any(|name| name == id.name.as_str()) => {
            Source::Expression(expr)
        }
        _ => Source::Unknown,
    }
}

// Capture each read when the RHS evaluates it. Nested literals share the
// write history, but later writes cannot change an already captured value.
fn literal_source<'a>(expr: &'a Expression<'a>, writes: &mut FxHashSet<String>) -> Source<'a> {
    match unwrap_ts_wrappers(expr) {
        Expression::ArrayExpression(array) => {
            let mut items = Vec::with_capacity(array.elements.len());
            for element in &array.elements {
                items.push(match element {
                    ArrayExpressionElement::SpreadElement(spread) => {
                        writes.extend(written_identifiers(&spread.argument));
                        Source::UnknownPosition
                    }
                    ArrayExpressionElement::Elision(_) => Source::Undefined,
                    _ => literal_source(element.to_expression(), writes),
                });
            }
            Source::Array(items)
        }
        Expression::Identifier(id) if writes.contains(id.name.as_str()) => Source::Unknown,
        _ => {
            writes.extend(written_identifiers(expr));
            if undefined_expression(expr) {
                Source::Undefined
            } else {
                Source::Expression(expr)
            }
        }
    }
}

fn invalidate_binding_pattern<'a>(
    pattern: &'a BindingPattern<'a>,
    out: &mut Vec<ProjectedBinding<'a>>,
) {
    for id in pattern.get_binding_identifiers() {
        out.push(ProjectedBinding {
            name: id.name.to_string(),
            init: None,
        });
    }
}
