use super::expression::set_values;
use super::{
    expression, unwrap_ts_wrappers, Argument, Arm, CallExpression, Expression, Node, ScopeVisitor,
    MAX_EMBEDDED_SQL_VARIANTS,
};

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
    super::argument_values::helper_arms(visitor, call, name, args, depth)
}
