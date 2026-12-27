use super::{RunsOn, Segment};
use crate::runner_policy::matrix_expand::Expansion;
use serde_yaml::Value;
use std::collections::BTreeSet;

#[path = "render_lookup.rs"]
mod lookup;
#[path = "render_scalar.rs"]
mod scalar;
pub(super) use lookup::lookup_path;
pub use lookup::{lookup_value_path, LookupBudget, LookupError, MAX_LOOKUP_WORK};
pub use scalar::scalar_string;

const MAX_RENDERED_BYTES: usize = 1024 * 1024;

pub(super) fn render_rows(expanded: Expansion<'_>, segments: &[Segment<'_>]) -> RunsOn {
    render_rows_with_budgets(expanded, segments, MAX_RENDERED_BYTES, MAX_LOOKUP_WORK)
}

pub(super) fn render_rows_with_budgets(
    expanded: Expansion<'_>,
    segments: &[Segment<'_>],
    rendered_byte_limit: usize,
    lookup_work_limit: usize,
) -> RunsOn {
    let mut labels = BTreeSet::new();
    let mut unresolved = expanded.reason;
    let mut array_seen = false;
    let mut bytes_left = rendered_byte_limit;
    let mut lookup_budget = LookupBudget::with_limit(lookup_work_limit);
    let mut lookup_exhausted = false;
    for row in &expanded.rows {
        if lookup_exhausted {
            break;
        }
        let mut rendered = String::new();
        let mut row_unresolved = false;
        for segment in segments {
            match segment {
                Segment::Literal(text) => {
                    row_unresolved |=
                        !append(text, &mut rendered, &mut bytes_left, &mut unresolved);
                }
                Segment::MatrixPath(path) => match lookup_path(row, path, &mut lookup_budget) {
                    Ok(Some(Value::Sequence(_)))
                        if segments.len() == 1
                            && matches!(segments.first(), Some(Segment::MatrixPath(_))) =>
                    {
                        array_seen = true;
                        row_unresolved = true;
                        break;
                    }
                    Ok(Some(value)) => match scalar_string(value) {
                        Some(text) => {
                            if let Err(LookupError::BudgetExceeded) =
                                lookup_budget.examine(text.len().saturating_add(1))
                            {
                                unresolved.get_or_insert_with(|| {
                                    "matrix property lookup exceeds its work budget".into()
                                });
                                lookup_exhausted = true;
                                row_unresolved = true;
                                break;
                            }
                            if text.contains("${{") {
                                let msg = format!(
                                    "matrix value for `matrix.{}` is not a static scalar",
                                    path.join(".")
                                );
                                unresolved.get_or_insert(msg);
                                row_unresolved = true;
                            } else {
                                row_unresolved |=
                                    !append(&text, &mut rendered, &mut bytes_left, &mut unresolved);
                            }
                        }
                        None => {
                            let msg = format!(
                                "matrix value for `matrix.{}` is not a static scalar",
                                path.join(".")
                            );
                            unresolved.get_or_insert(msg);
                            row_unresolved = true;
                        }
                    },
                    Ok(None) => {}
                    Err(LookupError::Unresolved) => {
                        let msg = format!(
                            "matrix object for `matrix.{}` cannot be resolved statically",
                            path.join(".")
                        );
                        unresolved.get_or_insert(msg);
                        row_unresolved = true;
                    }
                    Err(LookupError::BudgetExceeded) => {
                        unresolved.get_or_insert_with(|| {
                            "matrix property lookup exceeds its work budget".into()
                        });
                        lookup_exhausted = true;
                        row_unresolved = true;
                        break;
                    }
                },
            }
        }
        if row_unresolved {
            continue;
        }
        let label = rendered.trim();
        if label.is_empty() {
            unresolved.get_or_insert_with(|| {
                "matrix expansion produced an empty runner label".to_string()
            });
            continue;
        }
        rendered.truncate(rendered.trim_end().len());
        rendered.drain(..rendered.len() - rendered.trim_start().len());
        labels.insert(rendered);
    }
    if array_seen {
        return if labels.is_empty() {
            RunsOn::Array
        } else {
            RunsOn::ArrayWithLabels {
                labels,
                reason: unresolved,
            }
        };
    }
    if let Some(reason) = unresolved {
        return if labels.is_empty() {
            RunsOn::Unanalyzable(reason)
        } else {
            RunsOn::Partial { labels, reason }
        };
    }
    RunsOn::Labels(labels)
}

fn append(
    text: &str,
    output: &mut String,
    bytes_left: &mut usize,
    reason: &mut Option<String>,
) -> bool {
    let Some(left) = bytes_left.checked_sub(text.len()) else {
        reason.get_or_insert_with(|| "`runs-on` exceeds its matrix label byte budget".into());
        return false;
    };
    *bytes_left = left;
    output.push_str(text);
    true
}

#[cfg(test)]
#[path = "render_tests.rs"]
mod tests;
