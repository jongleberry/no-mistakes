//! The closed strings a helper argument can hold, from whichever value model
//! knows it: literal arms, a typed binding, or a `const` ternary.
use super::{expression, unwrap_ts_wrappers, Arm, Expression, Node, ScopeVisitor};

pub(super) fn of(
    visitor: &ScopeVisitor<'_>,
    argument: &Expression<'_>,
    depth: u8,
) -> Option<Vec<Arm>> {
    if let Some(values) = expression(visitor, argument, depth) {
        return Some(values);
    }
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
