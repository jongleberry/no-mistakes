use super::{patterns, BTreeMap, Expression};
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
    expand(pending, bindings)
}

pub(super) fn array<'a>(
    value: &'a Expression<'a>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
) -> Arguments<'a> {
    expand(vec![(Some(value), true)], bindings)
}

fn expand<'a>(
    mut pending: Vec<(Option<&'a Expression<'a>>, bool)>,
    bindings: &BTreeMap<String, &'a Expression<'a>>,
) -> Arguments<'a> {
    let mut values = Vec::new();
    let mut remaining = 256;
    while let Some((arg, spread)) = pending.pop() {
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
        remaining -= 1;
        pending.extend(array.elements.iter().rev().map(|element| match element {
            ArrayExpressionElement::SpreadElement(spread) => (Some(&spread.argument), true),
            _ => (element.as_expression(), false),
        }));
    }
    Arguments {
        values,
        incomplete: false,
    }
}
