use super::clause_enabled;
use super::messages::{
    has_tracked_candidate, message, sql_finding, unresolved_search_path_message,
};
use super::{ColumnIndex, CompiledOptions, Tracked};
use crate::codebase::postgres::idents::relation_suffix_key;
use crate::codebase::postgres::statements::{SqlColumnClause, SqlColumnUseFact};
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::borrow::Cow;

pub(super) struct ColumnCheckOutput {
    pub(super) findings: Vec<RuleFinding>,
    pub(super) unresolved: Vec<(usize, SqlColumnClause, String, String)>,
}

enum Resolved<'a> {
    Found(Cow<'a, str>, &'a ColumnIndex),
    Unresolved,
    Missing,
}

enum OwnerLookup {
    Resolved(String),
    Unresolved(String),
    Missing,
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
pub(super) fn column_findings(
    file: &str,
    uses: &[SqlColumnUseFact],
    opts: &CompiledOptions,
    tracked: &[Tracked],
    columns: &ColumnIndex,
) -> Vec<RuleFinding> {
    column_checks_active(file, uses, opts, tracked, columns, None, None).findings
}

pub(super) fn column_checks_active(
    file: &str,
    uses: &[SqlColumnUseFact],
    opts: &CompiledOptions,
    tracked: &[Tracked],
    columns: &ColumnIndex,
    active: Option<(&[Tracked], &ColumnIndex)>,
    search_path: Option<&SqlCreationNamespace>,
) -> ColumnCheckOutput {
    let mut findings = Vec::new();
    let mut unresolved = Vec::new();
    for use_ in uses {
        if !clause_enabled(use_.clause, opts) {
            continue;
        }
        match owner_active(use_, columns, active.map(|(_, index)| index), search_path) {
            OwnerLookup::Resolved(table) => {
                let tracked = active
                    .filter(|(_, index)| index.columns.contains_key(&table))
                    .map_or(tracked, |(items, _)| items);
                let Some(column) = tracked
                    .iter()
                    .find(|item| item.matches_table(&table) && item.column == use_.column)
                else {
                    continue;
                };
                findings.push(sql_finding(
                    file,
                    use_.line.max(1),
                    &message(use_.clause, column),
                    &column.column,
                ));
            }
            OwnerLookup::Unresolved(table)
                if has_tracked_candidate(use_, &table, tracked, active.map(|(items, _)| items)) =>
            {
                let line = use_.line.max(1);
                if opts.fail_unanalyzable {
                    findings.push(sql_finding(
                        file,
                        line,
                        &unresolved_search_path_message(&table, &use_.column),
                        "unanalyzable",
                    ));
                } else if opts.advise_unanalyzable {
                    unresolved.push((line, use_.clause, table, use_.column.clone()));
                }
            }
            OwnerLookup::Unresolved(_) | OwnerLookup::Missing => {}
        }
    }
    ColumnCheckOutput {
        findings,
        unresolved,
    }
}

pub(super) fn owner(use_: &SqlColumnUseFact, columns: &ColumnIndex) -> Option<String> {
    match owner_active(use_, columns, None, None) {
        OwnerLookup::Resolved(table) => Some(table),
        OwnerLookup::Unresolved(_) | OwnerLookup::Missing => None,
    }
}

fn resolve<'a>(
    table: &'a str,
    base: &'a ColumnIndex,
    active: Option<&'a ColumnIndex>,
    search_path: Option<&SqlCreationNamespace>,
) -> Resolved<'a> {
    if matches!(search_path, Some(SqlCreationNamespace::Unresolved))
        && relation_suffix_key(table) == table
    {
        return Resolved::Unresolved;
    }
    let explicit = search_path.filter(|path| {
        matches!(
            path,
            SqlCreationNamespace::Single(_) | SqlCreationNamespace::Ordered(_)
        )
    });
    if explicit.is_some() {
        let known = |key: &str| {
            let permanent = active
                .and_then(|index| index.live_permanent.as_ref())
                .filter(|_| !key.starts_with("pg_temp."))
                .map_or_else(|| base.columns.contains_key(key), |live| live.contains(key));
            permanent
                || base.external_relations.contains(key)
                || active.is_some_and(|index| index.columns.contains_key(key))
        };
        let key = match SqlCreationNamespace::mutation_key(explicit, table, None, known) {
            Some(key) if known(&key) => key,
            _ if known(table) => Cow::Borrowed(table),
            Some(other) => other,
            None => return Resolved::Missing,
        };
        let index = active
            .filter(|index| index.columns.contains_key(key.as_ref()))
            .unwrap_or(base);
        return Resolved::Found(key, index);
    }
    if let Some(active) = active {
        let key = active.resolve(table);
        if active.columns.contains_key(key) {
            return Resolved::Found(Cow::Borrowed(key), active);
        }
    }
    Resolved::Found(Cow::Borrowed(base.resolve(table)), base)
}

fn owner_active(
    use_: &SqlColumnUseFact,
    columns: &ColumnIndex,
    active: Option<&ColumnIndex>,
    search_path: Option<&SqlCreationNamespace>,
) -> OwnerLookup {
    if !use_.table.is_empty() {
        return match resolve(&use_.table, columns, active, search_path) {
            Resolved::Found(key, _) => OwnerLookup::Resolved(key.into_owned()),
            Resolved::Unresolved => OwnerLookup::Unresolved(use_.table.clone()),
            Resolved::Missing => OwnerLookup::Missing,
        };
    }
    let Some(candidates) = use_.candidate_tables.as_ref() else {
        return OwnerLookup::Missing;
    };
    let mut hits = Vec::new();
    let mut saw_unresolved = false;
    let mut incomplete = false;
    for table in candidates {
        match resolve(table, columns, active, search_path) {
            Resolved::Found(key, index) => {
                let Some(cols) = index.columns.get(key.as_ref()) else {
                    incomplete = true;
                    continue;
                };
                if cols.contains(&use_.column) {
                    hits.push(key.into_owned());
                }
            }
            Resolved::Unresolved => saw_unresolved = true,
            Resolved::Missing => incomplete = true,
        }
    }
    if saw_unresolved {
        OwnerLookup::Unresolved(candidates.join(", "))
    } else if !incomplete && hits.len() == 1 {
        OwnerLookup::Resolved(hits.pop().expect("single hit"))
    } else {
        OwnerLookup::Missing
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
