//! Map recovered placeholder indexes onto the template holes that occupy them.
use super::bindings::Bindings;
use super::identifier_positions::{aligned, aligned_with_bounds};
use crate::sql_cross_file::prepared::Facts;
use no_mistakes_ts_facts::extract::ValueExpression;

use no_mistakes_ts_facts::fx::FxHashSet;
use std::path::Path;

use super::super::SqlCall;

/// Identifier-position holes, then every other hole. `None` when placeholder
/// indexes cannot be aligned, so the caller classifies every hole instead.
pub(super) fn split<'a>(
    facts: &'a dyn Facts,
    call: &SqlCall<'_>,
    bindings: &Bindings<'a>,
) -> Option<(Vec<&'a ValueExpression>, Vec<&'a ValueExpression>)> {
    let mut bounds = Default::default();
    let (indexes, max_index) = aligned_with_bounds(call.call, &mut bounds)?;
    let value_call = facts
        .get_ts_facts(&call.file)?
        .value_flow
        .calls
        .iter()
        .find(|value_call| (value_call.offset, value_call.end) == call.span)?;
    let holes = template_holes(bindings, &call.file, value_call, max_index)?;
    if holes.len() != max_index || indexes.is_empty() {
        return None;
    }
    let mut taken = vec![false; holes.len()];
    let mut selected = Vec::new();
    for index in &indexes {
        let position = usize::try_from(*index).ok()?.checked_sub(1)?;
        let hole = holes.get(position)?;
        selected.push(*hole);
        taken[position] = true;
    }
    let outside = holes
        .iter()
        .enumerate()
        .filter(|(offset, _)| !taken[*offset] && !bounds.contains(&((*offset + 1) as u32)))
        .map(|(_, hole)| *hole)
        .collect();
    Some((selected, outside))
}

/// The holes of an executor's tagged template argument that sit outside every
/// identifier position. `interpolations` judges the others.
pub(super) fn tagged_outside<'a>(
    facts: &'a dyn Facts,
    call: &SqlCall<'_>,
) -> Vec<&'a ValueExpression> {
    let outside = || {
        let (indexes, max_index) = aligned(call.call)?;
        let flow = facts.get_ts_facts(&call.file)?.value_flow;
        let at = |span| {
            flow.calls
                .iter()
                .find(move |value| (value.offset, value.end) == span)
        };
        let ValueExpression::Call(start, end) = at(call.span)?.arguments.first()? else {
            return None;
        };
        if !flow.tagged_templates.contains_key(&(*start, *end)) {
            return None;
        }
        let holes = at((*start, *end))?.arguments.get(1..)?;
        (holes.len() == max_index).then(|| {
            holes
                .iter()
                .enumerate()
                .filter(|(position, _)| {
                    !indexes.iter().any(|index| *index as usize == position + 1)
                })
                .map(|(_, hole)| hole)
                .collect::<Vec<_>>()
        })
    };
    outside().unwrap_or_default()
}

fn template_holes<'a>(
    bindings: &Bindings<'a>,
    file: &Path,
    value_call: &'a no_mistakes_ts_facts::extract::ValueCall,
    max_index: usize,
) -> Option<Vec<&'a ValueExpression>> {
    let arguments = value_call.arguments.as_slice();
    let first = arguments.first()?;
    let mut seen = FxHashSet::default();
    if let Some(parts) = template_parts(bindings, file, first, &mut seen) {
        return Some(parts);
    }
    if matches!(first, ValueExpression::Unknown) && arguments.len() == max_index.saturating_add(1) {
        return Some(arguments[1..].iter().collect());
    }
    None
}

fn template_parts<'a>(
    bindings: &Bindings<'a>,
    file: &Path,
    expr: &'a ValueExpression,
    seen: &mut FxHashSet<(usize, String, u32)>,
) -> Option<Vec<&'a ValueExpression>> {
    match expr {
        ValueExpression::Derived(parts) => Some(parts.iter().collect()),
        ValueExpression::Awaited(inner) => template_parts(bindings, file, inner, seen),
        ValueExpression::Named {
            name,
            scope,
            offset,
            ..
        } => {
            let binding = bindings.value(file, scope.unwrap_or(0), name, *offset)?;
            if !seen.insert((binding.scope, binding.name.clone(), binding.declared_at)) {
                return None;
            }
            let value = super::alias_templates::resolve(bindings, file, expr)?;
            template_parts(bindings, file, value, seen)
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests;
