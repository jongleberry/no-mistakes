//! SQL-domain rows projected from the shared derived-array evaluator.
use super::{Row, Rows};
pub(super) use chain::{has_call_spread, join_root_start, note_spread, shared_roots, Chains};
pub(in crate::embedded::walk) use join::join_text;
use no_mistakes_ts_facts::derived_arrays::Val;
pub(super) use no_mistakes_ts_facts::derived_arrays::{expression_values, Ctx, Vals};
mod chain;
mod effects;
mod join;

/// A set member as an identifier row: its string fields, or a bare string.
/// Other fields (booleans) are not columns, so reading one abstains.
fn row(value: &Val) -> Option<Row> {
    match value {
        Val::Str(s) => Some(Row::from_iter([(String::new(), s.clone())])),
        Val::Obj(fields) => Some(
            fields
                .iter()
                .filter_map(|(key, value)| match value {
                    Val::Str(s) => Some((key.clone(), s.clone())),
                    _ => None,
                })
                .collect(),
        ),
        _ => None,
    }
}

pub(super) fn rows(values: &[Val]) -> Option<Rows> {
    let items = values
        .iter()
        .take(64)
        .map(row)
        .collect::<Option<Vec<_>>>()?;
    (!values.is_empty()).then_some(Rows {
        items,
        count: values.len(),
    })
}
