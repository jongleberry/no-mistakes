use crate::catalog::names::normalize_table_name;
use crate::fx::{FxHashMap, FxHashSet};

pub(super) fn matches_column(entry: &str, table: &str, column: &str) -> bool {
    entry
        .strip_prefix("column:")
        .and_then(|entry| entry.strip_suffix(column))
        .and_then(|prefix| prefix.strip_suffix('.'))
        .is_some_and(|prefix| normalize_table_name(prefix) == normalize_table_name(table))
}

pub(super) fn ambiguous_columns<'a, 'b>(
    selectors: impl Iterator<Item = &'a str>,
    candidates: impl IntoIterator<Item = (&'b str, &'b str)>,
) -> Vec<bool> {
    let mut columns = FxHashMap::<String, FxHashSet<&str>>::default();
    for (table, column) in candidates {
        columns
            .entry(normalize_table_name(table))
            .or_default()
            .insert(column);
    }
    selectors
        .map(|selector| {
            let Some(selector) = selector.strip_prefix("column:") else {
                return false;
            };
            selector
                .match_indices('.')
                .filter(|(dot, _)| {
                    let (table, column) = selector.split_at(*dot);
                    columns
                        .get(&normalize_table_name(table))
                        .is_some_and(|names| names.contains(&column[1..]))
                })
                .nth(1)
                .is_some()
        })
        .collect()
}
