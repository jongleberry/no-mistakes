use super::super::extract_held_client_destructure_writes::{
    identifier_written_before, undefined_expression, written_identifiers,
};
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{ArrayExpressionElement, Expression};

#[derive(Clone, Copy)]
pub(super) enum Source<'a> {
    Expression(&'a Expression<'a>),
    Undefined,
    Unknown,
    UnknownPosition,
}

pub(super) struct LiteralArrayElements<'a> {
    items: Vec<LiteralArrayElement<'a>>,
    writes: Vec<Vec<String>>,
    inherited_writes: Vec<Vec<String>>,
    open_ended: bool,
}

#[derive(Clone, Copy)]
enum LiteralArrayElement<'a> {
    Exact(&'a Expression<'a>),
    Hole,
    Unknown,
    UnknownPosition,
}

pub(super) fn default_source<'a>(
    source: Source<'a>,
    expr: &'a Expression<'a>,
    mutated: &[String],
    out: &mut Vec<super::ProjectedBinding<'a>>,
) -> Source<'a> {
    // A selected default runs after earlier targets and before its own
    // binding. Literal values and arrays definitely skip the default.
    if let Source::Expression(value) = source {
        let value = unwrap_ts_wrappers(value);
        if value.is_literal() || matches!(value, Expression::ArrayExpression(_)) {
            return source;
        }
    }
    out.extend(
        written_identifiers(expr)
            .into_iter()
            .map(|name| super::ProjectedBinding { name, init: None }),
    );
    if !matches!(source, Source::Undefined) {
        return source;
    }
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(id) if !mutated.iter().any(|name| name == id.name.as_str()) => {
            Source::Expression(expr)
        }
        _ => Source::Unknown,
    }
}

pub(super) fn source_elements<'a>(
    source: Source<'a>,
    inherited_writes: &[Vec<String>],
) -> Option<LiteralArrayElements<'a>> {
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
        inherited_writes: inherited_writes.to_vec(),
        open_ended,
    })
}

pub(super) fn writes_before(elements: &LiteralArrayElements<'_>, index: usize) -> Vec<Vec<String>> {
    let mut writes = elements.inherited_writes.clone();
    writes.extend(elements.writes.iter().take(index).cloned());
    writes
}

pub(super) fn array_element_source<'a>(
    elements: &LiteralArrayElements<'a>,
    index: usize,
) -> Source<'a> {
    let written_before = |expr: &Expression<'_>| {
        identifier_written_before(&elements.inherited_writes, expr)
            || identifier_written_before(&elements.writes[..index.min(elements.writes.len())], expr)
    };
    match elements.items.get(index) {
        Some(LiteralArrayElement::Exact(expr)) if undefined_expression(expr) => Source::Undefined,
        Some(LiteralArrayElement::Exact(expr)) if written_before(expr) => Source::Unknown,
        Some(LiteralArrayElement::Exact(expr)) => Source::Expression(expr),
        Some(LiteralArrayElement::Hole) => Source::Undefined,
        Some(LiteralArrayElement::Unknown) => Source::Unknown,
        Some(LiteralArrayElement::UnknownPosition) => Source::UnknownPosition,
        None if elements.open_ended => Source::UnknownPosition,
        None => Source::Undefined,
    }
}
