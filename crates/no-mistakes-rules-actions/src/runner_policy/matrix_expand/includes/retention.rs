use super::super::comparison::ComparisonBudget;
use super::super::{matrix_entry_pairs, Expansion, RowBudget};
use super::projection::{
    changes_referenced_path, conflicts_with_original_axis, last_referenced_overlay,
    original_runner_roots,
};
use crate::runner_policy::matrix::{LookupBudget, MAX_LOOKUP_WORK};
use serde_yaml::Value;

pub(super) fn retain_original_runners(
    expanded: &mut Expansion<'_>,
    include: Option<&Value>,
    paths: &[&[&str]],
) {
    if include
        .and_then(Value::as_str)
        .is_some_and(|text| text.contains("${{"))
    {
        let mut lookups = LookupBudget::with_limit(MAX_LOOKUP_WORK);
        expanded
            .rows
            .retain(|row| original_runner_roots(row, paths, &mut lookups));
    } else {
        expanded.rows.clear();
    }
}

pub(in crate::runner_policy::matrix_expand) fn retain_after_base_limit(
    expanded: &mut Expansion<'_>,
    include: Option<&Value>,
    paths: &[&[&str]],
    budget: &mut RowBudget,
    comparisons: &mut ComparisonBudget,
) {
    let Some(include) = include else { return };
    if expanded.rows.is_empty() {
        return;
    }
    let Some(items) = include.as_sequence() else {
        retain_original_runners(expanded, Some(include), paths);
        return;
    };
    let mut lookups = LookupBudget::with_limit(MAX_LOOKUP_WORK);
    match last_referenced_overlay(items, paths, &mut lookups) {
        Ok(None) if !paths.is_empty() => return,
        Ok(_) => {}
        Err(_) => {
            expanded.rows.clear();
            return;
        }
    }
    for item in items {
        if item.as_str().is_some_and(|text| text.contains("${{")) {
            expanded
                .rows
                .retain(|row| original_runner_roots(row, paths, &mut lookups));
        } else {
            let Ok(pairs) = matrix_entry_pairs(item, "include", budget) else {
                expanded.rows.clear();
                return;
            };
            expanded.rows.retain(|row| {
                pairs.iter().all(|(key, value)| {
                    row.contains_key(key)
                        || matches!(
                            changes_referenced_path(
                                key,
                                row.get(key).copied(),
                                value,
                                paths,
                                &mut lookups,
                                comparisons,
                            ),
                            Ok(false)
                        )
                }) || matches!(
                    conflicts_with_original_axis(row, &pairs, &mut lookups),
                    Ok(true)
                )
            });
        }
        if expanded.rows.is_empty() {
            return;
        }
    }
}
