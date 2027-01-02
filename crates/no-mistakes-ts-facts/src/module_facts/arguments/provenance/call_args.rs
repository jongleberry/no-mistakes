//! Argument text and path origins for one call.
use super::super::path_origin::callee_root;
use super::super::{ArgumentText, PathAnchor, PathOrigin, PathProvenance, Projector};
use super::argument_source::ArgumentSource;
use oxc_ast::ast::{Argument, CallExpression, Expression};
use oxc_span::GetSpan;

/// Arguments after this index are never recorded.
pub(super) const MAX_ARGUMENTS: usize = 8;

/// Argument text is cut at this many bytes, on a char boundary.
const ARG_TEXT_LIMIT: usize = 80;

pub(super) fn record_arg_text(
    source: &ArgumentSource<'_>,
    call: &CallExpression<'_>,
    out: &mut PathProvenance,
    members: Vec<ArgumentText>,
) {
    let count = (call.arguments.len() <= 32
        && call
            .arguments
            .iter()
            .all(|arg| arg.as_expression().is_some()))
    .then_some(call.arguments.len());
    out.arg_counts.insert(call.span.start, count);
    let direct = call.arguments.iter().take(MAX_ARGUMENTS);
    let mut texts = Vec::with_capacity(direct.len() + members.len());
    for (index, argument) in direct.enumerate() {
        let text = argument_text(source, index, None, argument.span());
        if !text.text.is_empty() {
            texts.push(text);
        }
    }
    texts.extend(members);
    if !texts.is_empty() {
        out.arg_text.insert(call.span.start, texts);
    }
}

pub(super) fn argument_text(
    source: &ArgumentSource<'_>,
    index: usize,
    property: Option<String>,
    span: oxc_span::Span,
) -> ArgumentText {
    let raw = crate::ast::span_text(source.text, span);
    let mut text = String::with_capacity(raw.len().min(ARG_TEXT_LIMIT));
    for word in raw.split_whitespace() {
        if !text.is_empty() {
            text.push(' ');
        }
        let remaining = ARG_TEXT_LIMIT - text.len();
        if word.len() >= remaining {
            text.push_str(&word[..word.floor_char_boundary(remaining)]);
            break;
        }
        text.push_str(word);
    }
    ArgumentText {
        index,
        property,
        line: source.line(span.start),
        text,
    }
}

/// `sync.call(...)`, `.apply`, and `.bind` shift argument positions.
pub(super) fn rebinds_callee(callee: &Expression<'_>) -> bool {
    matches!(callee.get_inner_expression(), Expression::StaticMemberExpression(member)
        if matches!(member.property.name.as_str(), "call" | "apply" | "bind"))
}

/// Only anchors that can prove an owned or fixture root are kept, which bounds memory.
pub(super) fn argument_paths<'a>(
    projector: &mut Projector<'a, '_>,
    call: &CallExpression<'a>,
    out: &mut PathProvenance,
) -> Vec<(usize, std::sync::Arc<PathOrigin>)> {
    let mut paths = Vec::new();
    let mut unproven = Vec::new();
    for index in 0..MAX_ARGUMENTS {
        let Some(origin) = projector.argument_origin(call, index) else {
            break;
        };
        if origin
            .atoms()
            .iter()
            .any(|atom| atom.param.is_some() && atom.param_member.is_none())
        {
            if let Some(expression) = projector.argument_expression(call, index) {
                let effects = projector.forwarded_member_effects(expression, 0);
                if !effects.is_empty() {
                    out.arg_member_effects
                        .entry(call.span.start)
                        .or_default()
                        .extend(effects.into_iter().map(|effect| (index, effect)));
                }
            }
        }
        if (origin.anchor == PathAnchor::Relative || origin.param.is_some())
            && !origin.inexact_components
            && call
                .arguments
                .get(index)
                .and_then(Argument::as_expression)
                .is_some_and(|value| {
                    if origin.param.is_some() {
                        projector.forwarded_glob(value, 0)
                    } else {
                        literal_path(projector, value)
                    }
                })
            && call
                .arguments
                .iter()
                .take(index)
                .all(|arg| arg.as_expression().is_some())
        {
            out.literal_path_args.insert((call.span.start, index, None));
        }
        // A folded template can contain a linked prefix before a parent step.
        if index == 0 && origin.anchor == PathAnchor::Relative && origin.raw_parent_steps {
            if let Some(text) = projector
                .argument_expression(call, index)
                .and_then(|expr| projector.path_text(expr, 0))
            {
                out.relative_parent_targets.insert(call.span.start, text);
            }
        }
        if kept(&origin) {
            paths.push((index, projector.immutable.share_origin(origin)));
        } else {
            if !call.optional
                && call
                    .arguments
                    .iter()
                    .take(index)
                    .all(|arg| arg.as_expression().is_some())
            {
                if let Some(offset) = call
                    .arguments
                    .get(index)
                    .and_then(Argument::as_expression)
                    .and_then(|expr| projector.getter_argument(expr))
                {
                    out.getter_args.insert((call.span.start, index), offset);
                }
            }
            unproven.push((index, projector.immutable.share_origin(origin)));
        }
    }
    if !unproven.is_empty() {
        out.arg_unproven.insert(call.span.start, unproven);
    }
    paths
}

fn kept(origin: &PathOrigin) -> bool {
    origin.atoms().iter().any(|origin| {
        matches!(
            origin.anchor,
            PathAnchor::Temp | PathAnchor::Module | PathAnchor::Cwd
        ) || origin.param.is_some()
            || origin.environment().is_some()
            || origin.getter.is_some()
    })
}

/// `it(...)` / `test(...)` (including `.only` / `.skip`) with a function body.
pub(super) fn test_callback(call: &CallExpression<'_>) -> Option<(u32, u32)> {
    if !matches!(callee_root(&call.callee)?, "it" | "test") {
        return None;
    }
    call.arguments.iter().find_map(|argument| {
        match argument.as_expression()?.get_inner_expression() {
            Expression::ArrowFunctionExpression(function) => {
                Some((function.span.start, function.span.end))
            }
            Expression::FunctionExpression(function) => {
                Some((function.span.start, function.span.end))
            }
            _ => None,
        }
    })
}

// Exact join projection already checks the Node binding. Restrict its inputs
// to strings so a projected getter cannot stand in for an unawaited Promise.
fn literal_path<'a>(projector: &mut Projector<'a, '_>, expression: &Expression<'a>) -> bool {
    match expression.get_inner_expression() {
        Expression::StringLiteral(_) => true,
        Expression::CallExpression(call) => projector.literal_join(call, false, false, |_| true),
        _ => false,
    }
}
