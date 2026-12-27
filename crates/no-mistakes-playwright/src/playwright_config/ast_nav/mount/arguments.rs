use super::{patterns, BTreeMap, Expression};
use crate::playwright_config::writes::MountWrites;
use oxc_ast::ast::{Argument, ArrayExpressionElement, CallExpression, ObjectPropertyKind};

pub(super) struct Arguments<'a> {
    pub values: Vec<Option<&'a Expression<'a>>>,
    pub incomplete: bool,
}

impl Arguments<'_> {
    pub(super) fn uncertain(&self, params: Option<&oxc_ast::ast::FormalParameters<'_>>) -> bool {
        self.incomplete
            && params.map_or(self.values.is_empty(), |params| {
                params.rest.is_some() || self.values.len() < params.items.len()
            })
    }
}

/// Expand array spreads in argument order, retaining holes so later
/// arguments do not shift. Bound expansion for recursive array aliases.
pub(super) fn values<'a>(
    call: &'a CallExpression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    written: &MountWrites,
) -> Arguments<'a> {
    let pending: Vec<_> = call
        .arguments
        .iter()
        .rev()
        .map(|arg| match arg {
            Argument::SpreadElement(spread) => (Some(&spread.argument), true),
            _ => (arg.as_expression(), false),
        })
        .collect();
    expand(pending, bindings, Some(written))
}

pub(super) fn array<'a>(
    array: &'a oxc_ast::ast::ArrayExpression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    written: Option<&MountWrites>,
) -> Arguments<'a> {
    // The caller checks writes to the outer array at the selected index.
    // Nested spreads must consult the array they read before flattening.
    let pending = array.elements.iter().rev().map(element).collect();
    expand(pending, bindings, written)
}

fn element<'a>(item: &'a ArrayExpressionElement<'a>) -> (Option<&'a Expression<'a>>, bool) {
    match item {
        ArrayExpressionElement::SpreadElement(spread) => (Some(&spread.argument), true),
        _ => (item.as_expression(), false),
    }
}

fn expand<'a>(
    mut pending: Vec<(Option<&'a Expression<'a>>, bool)>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
    written: Option<&MountWrites>,
) -> Arguments<'a> {
    let mut values = Vec::new();
    let mut remaining = 256;
    let mut cutoff = usize::MAX;
    while let Some((arg, spread)) = pending.pop() {
        if values.len() >= cutoff {
            break;
        }
        if !spread {
            values.push(arg);
            continue;
        }
        let Some(Expression::ArrayExpression(array)) =
            arg.map(|value| patterns::resolve(value, bindings))
        else {
            return Arguments {
                values,
                incomplete: true,
            };
        };
        if remaining == 0 {
            return Arguments {
                values,
                incomplete: true,
            };
        }
        if let Some(index) = written.and_then(|writes| writes.first_changed_slot(array.span.start))
        {
            cutoff = cutoff.min(values.len().saturating_add(index));
            if index >= array.elements.len() {
                // Writes can grow a sparse array. Keep known prefix slots,
                // but never shift later arguments into an unknown position.
                pending.clear();
                if array.elements.is_empty() {
                    values.resize(index.min(256) + values.len(), None);
                }
            }
        }
        remaining -= 1;
        pending.extend(array.elements.iter().rev().map(element));
    }
    Arguments {
        values,
        incomplete: cutoff != usize::MAX,
    }
}

// An identifier inside an argument literal belongs to the caller even when
// the callee introduces a parameter with the same name. Keep its source span
// distinct from references in the function body.
pub(super) fn capture<'a>(
    value: &'a Expression<'a>,
    params: &oxc_ast::ast::FormalParameters<'_>,
    caller: &BTreeMap<String, &'a Expression<'a>>,
    bindings: &mut BTreeMap<String, &'a Expression<'a>>,
) {
    let names: std::collections::BTreeSet<_> = params
        .items
        .iter()
        .flat_map(|param| param.pattern.get_binding_identifiers())
        .map(|id| id.name.as_str())
        .filter(|name| caller.contains_key(*name))
        .collect();
    if names.is_empty() {
        return;
    }
    let mut pending = vec![value];
    while let Some(value) = pending.pop() {
        let inner = value.get_inner_expression();
        if let Some(member) = inner.as_member_expression() {
            pending.push(member.object());
            continue;
        }
        match inner {
            Expression::Identifier(id) if names.contains(id.name.as_str()) => {
                if let Some(source) = caller.get(id.name.as_str()) {
                    bindings
                        .entry(format!(":{}", id.span.start))
                        .or_insert(*source);
                }
            }
            Expression::ConditionalExpression(choice) => {
                pending.extend([&choice.consequent, &choice.alternate]);
            }
            Expression::ObjectExpression(object) => {
                for property in &object.properties {
                    match property {
                        ObjectPropertyKind::ObjectProperty(field) => pending.push(&field.value),
                        ObjectPropertyKind::SpreadProperty(spread) => {
                            pending.push(&spread.argument);
                        }
                        ObjectPropertyKind::MethodProperty(_) => {}
                    }
                }
            }
            Expression::ArrayExpression(array) => {
                pending.extend(
                    array
                        .elements
                        .iter()
                        .filter_map(|item| item.as_expression()),
                );
            }
            _ => {}
        }
    }
}

pub(super) fn captured<'a>(
    value: &'a Expression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
) -> &'a Expression<'a> {
    // A single spread copies the caller's fields without overriding any.
    // Keep mixed literals intact so property order still determines the mount.
    let inner = value.get_inner_expression();
    let source = match inner {
        Expression::ObjectExpression(object) => match object.properties.as_slice() {
            [ObjectPropertyKind::SpreadProperty(spread)] => spread.argument.get_inner_expression(),
            _ => return value,
        },
        _ => inner,
    };
    if let Expression::Identifier(id) = source {
        if let Some(captured) = bindings.get(&format!(":{}", id.span.start)) {
            if matches!(inner, Expression::Identifier(_))
                || matches!(
                    captured.get_inner_expression(),
                    Expression::ObjectExpression(_)
                )
            {
                return captured;
            }
        }
    }
    value
}
