use super::expression::{compatible, set_values};
use super::{
    byte_offset_to_line, expression, unwrap_ts_wrappers, Argument, Arm, CallExpression, Expression,
    GetSpan, Node, ScopeVisitor, MAX_EMBEDDED_SQL_VARIANTS,
};
use crate::embedded::helpers::{LiteralArg, SiteArg};

pub(super) fn recover(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    depth: u8,
) -> Option<Vec<Arm>> {
    if call.optional
        || call
            .arguments
            .iter()
            .any(|arg| matches!(arg, Argument::SpreadElement(_)))
    {
        return None;
    }
    let Expression::Identifier(id) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    let name = id.name.as_str();
    if visitor.shadowed_locally(name) {
        return None;
    }
    if let Some(assertion) = visitor.literal_objects.closed.assertions.get(name) {
        return assertion_values(visitor, call, assertion.allowlist_argument, depth);
    }
    helper_values(visitor, call, name, depth)
}
fn assertion_values(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    index: usize,
    depth: u8,
) -> Option<Vec<Arm>> {
    let argument = call.arguments.get(index)?.as_expression()?;
    let argument = unwrap_ts_wrappers(argument);
    let values = if let Expression::NewExpression(created) = argument {
        set_values(visitor, created, depth - 1)?
    } else {
        expression(visitor, argument, depth - 1)?
    };
    let mut result = Vec::new();
    for arm in values {
        let (Node::Array(items) | Node::Set(items)) = arm.node else {
            return None;
        };
        for (i, item) in items.into_iter().enumerate() {
            let Node::Text(_) = item else { return None };
            let mut choices = arm.choices.clone();
            choices.push((u64::from(call.span.start) | (1 << 63), i as u32));
            result.push(Arm {
                node: item,
                choices,
                root: arm.root.clone(),
                provenance: None,
                type_annotation: false,
            });
        }
    }
    (!result.is_empty() && result.len() <= MAX_EMBEDDED_SQL_VARIANTS).then_some(result)
}
fn helper_values(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    name: &str,
    depth: u8,
) -> Option<Vec<Arm>> {
    if let Some(arms) = super::frozen_return::arms(visitor, call, name, depth) {
        return Some(arms);
    }
    if !visitor.functions.has_program(name) {
        return None;
    }
    let args = super::super::imported::clause_args(visitor, call)?;
    let mut alternatives = vec![Expanded {
        args,
        choices: Vec::new(),
        type_annotation: false,
    }];
    for (index, argument) in call.arguments.iter().enumerate() {
        let argument = argument.as_expression()?;
        let Some(values) = super::argument_values::of(visitor, argument, depth - 1) else {
            continue;
        };
        alternatives = expand_argument(visitor, argument, index, alternatives, &values)?;
    }
    let mut arms = Vec::new();
    for alternative in &alternatives {
        for (text, provenance) in visitor
            .functions
            .identifier_clause_values(name, &alternative.args)?
        {
            let mut choices = alternative.choices.clone();
            choices.push((u64::from(call.span.start) | (1 << 63), arms.len() as u32));
            arms.push(Arm {
                node: Node::Text(text),
                choices,
                root: None,
                provenance,
                type_annotation: alternative.type_annotation,
            });
        }
    }
    if arms.is_empty() {
        return None;
    }
    Some(arms)
}

struct Expanded {
    args: Vec<SiteArg>,
    choices: Vec<(u64, u32)>,
    /// An argument was expanded from a declared type, which proves nothing at
    /// run time.
    type_annotation: bool,
}

fn expand_argument(
    visitor: &ScopeVisitor<'_>,
    argument: &Expression<'_>,
    index: usize,
    alternatives: Vec<Expanded>,
    values: &[Arm],
) -> Option<Vec<Expanded>> {
    let mut expanded = Vec::new();
    for alternative in &alternatives {
        for value in values {
            if value.root.is_some() {
                return None;
            }
            let Node::Text(text) = &value.node else {
                return None;
            };
            if !compatible(&alternative.choices, &value.choices) {
                continue;
            }
            let mut args = alternative.args.clone();
            args[index] = SiteArg::Literal(LiteralArg {
                text: text.clone(),
                line: byte_offset_to_line(visitor.source, argument.span().start as usize),
                origin: argument.span().start,
            });
            let mut choices = alternative.choices.clone();
            choices.extend(&value.choices);
            expanded.push(Expanded {
                args,
                choices,
                type_annotation: alternative.type_annotation || value.type_annotation,
            });
        }
    }
    if expanded.len() > MAX_EMBEDDED_SQL_VARIANTS {
        return None;
    }
    Some(expanded)
}
