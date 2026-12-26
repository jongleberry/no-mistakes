//! A helper call's arms: every argument with a closed set of strings is
//! expanded to them, and the helper is evaluated once per alternative.
//!
//! Literal arms are always expanded, and so are a string union written inline
//! on a parameter and a typed member of an object-typed parameter. A set read
//! from another declared type or a `const` ternary is expanded only while the
//! call stays within [`MAX_EMBEDDED_SQL_VARIANTS`]: past it, the widest such
//! arguments are left unexpanded, so a helper that never pastes them is still
//! read.
use super::expression::compatible;
use super::{
    byte_offset_to_line, expression, unwrap_ts_wrappers, Arm, CallExpression, Expression, GetSpan,
    Node, ScopeVisitor, MAX_EMBEDDED_SQL_VARIANTS,
};
use crate::embedded::helpers::{LiteralArg, SiteArg};

struct Listed {
    index: usize,
    start: u32,
    values: Vec<Arm>,
    /// Read from another declared type or a `const` ternary, so it may be left
    /// out.
    optional: bool,
}

struct Expanded {
    args: Vec<SiteArg>,
    choices: Vec<(u64, u32)>,
    /// An argument was expanded from a declared type, which proves nothing at
    /// run time.
    type_annotation: bool,
}

pub(super) fn helper_arms(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    name: &str,
    args: Vec<SiteArg>,
    depth: u8,
) -> Option<Vec<Arm>> {
    let mut listed = Vec::new();
    for (index, argument) in call.arguments.iter().enumerate() {
        let argument = argument.as_expression()?;
        let (values, optional) = match expression(visitor, argument, depth - 1) {
            Some(values) => (values, false),
            None => match typed_or_const(visitor, argument) {
                Some(values) => (values, true),
                None => continue,
            },
        };
        let start = argument.span().start;
        listed.push(Listed {
            index,
            start,
            values,
            optional,
        });
    }
    loop {
        let arms = match expand(visitor, &args, &listed) {
            Some(alternatives) => Some(evaluate(visitor, call, name, &alternatives)?),
            None => None,
        };
        let widest = listed
            .iter()
            .filter(|argument| argument.optional)
            .map(|argument| argument.values.len())
            .max();
        match (arms, widest) {
            // The helper's own branches multiply the alternatives too.
            (Some(arms), widest) if arms.len() <= MAX_EMBEDDED_SQL_VARIANTS || widest.is_none() => {
                return (!arms.is_empty()).then_some(arms);
            }
            // Every argument of that width goes, so their order decides nothing.
            (_, Some(widest)) => {
                listed.retain(|argument| !argument.optional || argument.values.len() < widest);
            }
            (_, None) => return None,
        }
    }
}

fn typed_or_const(visitor: &ScopeVisitor<'_>, argument: &Expression<'_>) -> Option<Vec<Arm>> {
    let argument = unwrap_ts_wrappers(argument);
    let Expression::Identifier(_) = argument else {
        return None;
    };
    let arm = |text: &str, choices, type_annotation| Arm {
        node: Node::Text(text.to_owned()),
        choices,
        root: None,
        provenance: None,
        type_annotation,
    };
    if let Some(column) = visitor.domain_column(argument) {
        let id = u64::from(column.id) | (1 << 63);
        return (column.count == column.values.len() && column.deferred.is_none()).then(|| {
            column
                .values
                .iter()
                .enumerate()
                .map(|(index, text)| arm(text, vec![(id, index as u32)], column.typed))
                .collect()
        });
    }
    let values = visitor.const_strings_of(argument)?;
    Some(
        values
            .into_iter()
            .map(|value| arm(&value.sql, value.choices, false))
            .collect(),
    )
}

/// Every consistent combination of the listed values, or `None` when there are
/// too many or a value is not a string.
fn expand(
    visitor: &ScopeVisitor<'_>,
    args: &[SiteArg],
    listed: &[Listed],
) -> Option<Vec<Expanded>> {
    let mut alternatives = vec![Expanded {
        args: args.to_vec(),
        choices: Vec::new(),
        type_annotation: false,
    }];
    for argument in listed {
        let mut expanded = Vec::new();
        for alternative in &alternatives {
            for value in &argument.values {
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
                args[argument.index] = SiteArg::Literal(LiteralArg {
                    text: text.clone(),
                    line: byte_offset_to_line(visitor.source, argument.start as usize),
                    origin: argument.start,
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
        alternatives = expanded;
    }
    Some(alternatives)
}

fn evaluate(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    name: &str,
    alternatives: &[Expanded],
) -> Option<Vec<Arm>> {
    let mut arms = Vec::new();
    for alternative in alternatives {
        for (text, provenance) in visitor.functions.identifier_clause_values(
            name,
            &alternative.args,
            visitor.arrays.projection_lists(call.span),
        )? {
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
    Some(arms)
}
