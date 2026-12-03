use super::clause_enabled;
use super::messages::{message, sql_finding};
use super::{ColumnIndex, CompiledOptions, Tracked};
use crate::codebase::postgres::statements::SqlColumnUseFact;
use no_mistakes_rule_kernel::finding::RuleFinding;

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
pub(super) fn column_findings(
    file: &str,
    uses: &[SqlColumnUseFact],
    opts: &CompiledOptions,
    tracked: &[Tracked],
    columns: &ColumnIndex,
) -> Vec<RuleFinding> {
    column_findings_active(file, uses, opts, tracked, columns, None)
}

pub(super) fn column_findings_active(
    file: &str,
    uses: &[SqlColumnUseFact],
    opts: &CompiledOptions,
    tracked: &[Tracked],
    columns: &ColumnIndex,
    active: Option<(&[Tracked], &ColumnIndex)>,
) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    for use_ in uses {
        if !clause_enabled(use_.clause, opts) {
            continue;
        }
        let Some(table) = owner_active(use_, columns, active.map(|(_, index)| index)) else {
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
    owner_active(use_, columns, None)
}

fn resolve<'a>(
    table: &'a str,
    base: &'a ColumnIndex,
    active: Option<&'a ColumnIndex>,
) -> (&'a str, &'a ColumnIndex) {
    if let Some(active) = active {
        let key = active.resolve(table);
        if active.columns.contains_key(key) {
            return (key, active);
        }
    }
    (base.resolve(table), base)
}

fn owner_active(
    use_: &SqlColumnUseFact,
    columns: &ColumnIndex,
    active: Option<&ColumnIndex>,
) -> Option<String> {
    if !use_.table.is_empty() {
        return Some(resolve(&use_.table, columns, active).0.to_owned());
    }
    let mut hits = Vec::new();
    for table in use_.candidate_tables.as_ref()? {
        let (key, index) = resolve(table, columns, active);
        let cols = index.columns.get(key)?;
        if cols.contains(&use_.column) {
            hits.push(key.to_owned());
        }
    }
    if hits.len() == 1 {
        hits.pop()
    } else {
        None
    }
}
