use super::{patterns, BTreeMap, Expression};
use crate::playwright_config::writes::MountWrites;
use oxc_ast::ast::{Argument, ArrayExpressionElement, CallExpression};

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
