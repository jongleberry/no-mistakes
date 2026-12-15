use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{ArrayExpressionElement, BindingPattern, Expression};

#[derive(Clone, Copy)]
enum Source<'a> {
    Expression(&'a Expression<'a>),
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
            Source::Undefined | Source::Unknown | Source::UnknownPosition => None,
        };
        Self { name, init }
    }
}

#[path = "extract_held_client_destructure_assign.rs"]
mod assignment;

use super::extract_held_client_destructure_writes::{
    identifier_written_before, undefined_expression, written_identifiers,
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
        mutated.extend(written_identifiers(init));
        binding_pattern(pattern, Source::Expression(init), &mutated, &mut out);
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
            let Some(elements) = source_elements(source) else {
                invalidate_binding_pattern(pattern, out);
                return;
            };
            for (index, element) in array.elements.iter().enumerate() {
                let source = array_element_source(&elements, index);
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

pub(super) struct LiteralArrayElements<'a> {
    items: Vec<LiteralArrayElement<'a>>,
    writes: Vec<Vec<String>>,
    open_ended: bool,
}

#[derive(Clone, Copy)]
enum LiteralArrayElement<'a> {
    Exact(&'a Expression<'a>),
    Hole,
    Unknown,
    UnknownPosition,
}

fn source_elements<'a>(source: Source<'a>) -> Option<LiteralArrayElements<'a>> {
    let Source::Expression(expr) = source else {
        return None;
    };
    let Expression::ArrayExpression(array) = unwrap_ts_wrappers(expr) else {
        return None;
    };
    let mut open_ended = false;
    let mut items = Vec::new();
    let mut writes = Vec::new();
    for item in &array.elements {
        let mut item_writes = Vec::new();
        let element = if open_ended {
            LiteralArrayElement::UnknownPosition
        } else {
            match item {
                ArrayExpressionElement::SpreadElement(_) => {
                    open_ended = true;
                    LiteralArrayElement::UnknownPosition
                }
                ArrayExpressionElement::Elision(_) => LiteralArrayElement::Hole,
                _ => item
                    .as_expression()
                    .map_or(LiteralArrayElement::Unknown, |expression| {
                        item_writes = written_identifiers(expression);
                        LiteralArrayElement::Exact(expression)
                    }),
            }
        };
        items.push(element);
        writes.push(item_writes);
    }
    Some(LiteralArrayElements {
        items,
        writes,
        open_ended,
    })
}

fn array_element_source<'a>(elements: &LiteralArrayElements<'a>, index: usize) -> Source<'a> {
    match elements.items.get(index) {
        Some(LiteralArrayElement::Exact(expr)) if undefined_expression(expr) => Source::Undefined,
        Some(LiteralArrayElement::Exact(expr))
            if identifier_written_before(&elements.writes[..index], expr) =>
        {
            Source::Unknown
        }
        Some(LiteralArrayElement::Exact(expr)) => Source::Expression(expr),
        Some(LiteralArrayElement::Hole) => Source::Undefined,
        Some(LiteralArrayElement::Unknown) => Source::Unknown,
        Some(LiteralArrayElement::UnknownPosition) => Source::UnknownPosition,
        None if elements.open_ended => Source::UnknownPosition,
        None => Source::Undefined,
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
