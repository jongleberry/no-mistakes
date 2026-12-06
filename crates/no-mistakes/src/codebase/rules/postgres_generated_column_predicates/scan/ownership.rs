use super::clause_enabled;
use super::messages::{message, sql_finding};
use super::{ColumnIndex, CompiledOptions, Tracked};
use crate::codebase::postgres::statements::SqlColumnUseFact;
use no_mistakes_postgres_sql::types::SqlCreationNamespace;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::borrow::Cow;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
pub(super) fn column_findings(
    file: &str,
    uses: &[SqlColumnUseFact],
    opts: &CompiledOptions,
    tracked: &[Tracked],
    columns: &ColumnIndex,
) -> Vec<RuleFinding> {
    column_findings_active(file, uses, opts, tracked, columns, None, None)
}

pub(super) fn column_findings_active(
    file: &str,
    uses: &[SqlColumnUseFact],
    opts: &CompiledOptions,
    tracked: &[Tracked],
    columns: &ColumnIndex,
    active: Option<(&[Tracked], &ColumnIndex)>,
    search_path: Option<&SqlCreationNamespace>,
) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    for use_ in uses {
        if !clause_enabled(use_.clause, opts) {
            continue;
        }
        let Some(table) = owner_active(use_, columns, active.map(|(_, index)| index), search_path)
        else {
            continue;
        };
        let tracked = active
            .filter(|(_, index)| index.columns.contains_key(&table))
            .map_or(tracked, |(items, _)| items);
        let Some(column) = tracked
            .iter()
            .find(|item| item.identity == table && item.column == use_.column)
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
    findings
}

pub(super) fn owner(use_: &SqlColumnUseFact, columns: &ColumnIndex) -> Option<String> {
    owner_active(use_, columns, None, None)
}

fn resolve<'a>(
    table: &'a str,
    base: &'a ColumnIndex,
    active: Option<&'a ColumnIndex>,
    search_path: Option<&SqlCreationNamespace>,
) -> Option<(Cow<'a, str>, &'a ColumnIndex)> {
    if matches!(search_path, Some(SqlCreationNamespace::Unresolved))
        && crate::codebase::postgres::idents::relation_suffix_key(table) == table
    {
        return None;
    }
    let explicit = search_path.filter(|path| {
        matches!(
            path,
            SqlCreationNamespace::Single(_) | SqlCreationNamespace::Ordered(_)
        )
    });
    if explicit.is_some() {
        let known = |key: &str| {
            base.columns.contains_key(key)
                || base.external_relations.contains(key)
                || active.is_some_and(|index| index.columns.contains_key(key))
        };
        let key = match SqlCreationNamespace::mutation_key(explicit, table, None, known) {
            Some(key) if known(&key) => key,
            _ if known(table) => Cow::Borrowed(table),
            other => other?,
        };
        let index = active
            .filter(|index| index.columns.contains_key(key.as_ref()))
            .unwrap_or(base);
        return Some((key, index));
    }
    if let Some(active) = active {
        let key = active.resolve(table);
        if active.columns.contains_key(key) {
            return Some((Cow::Borrowed(key), active));
        }
    }
    Some((Cow::Borrowed(base.resolve(table)), base))
}

fn owner_active(
    use_: &SqlColumnUseFact,
    columns: &ColumnIndex,
    active: Option<&ColumnIndex>,
    search_path: Option<&SqlCreationNamespace>,
) -> Option<String> {
    if !use_.table.is_empty() {
        return Some(
            resolve(&use_.table, columns, active, search_path)?
                .0
                .into_owned(),
        );
    }
    let mut hits = Vec::new();
    for table in use_.candidate_tables.as_ref()? {
        let (key, index) = resolve(table, columns, active, search_path)?;
        let cols = index.columns.get(key.as_ref())?;
        if cols.contains(&use_.column) {
            hits.push(key.into_owned());
        }
    }
    if hits.len() == 1 {
        hits.pop()
    } else {
        None
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
