use super::{finding, LOOKUP_INSERT_BEFORE_READ, RULE_ID};
use no_mistakes_postgres_engine::{EmbeddedSqlCall, EmbeddedSqlFileFacts, SqlStatementFileFacts};
use no_mistakes_postgres_sql::idents::parse_relation_identity;
use no_mistakes_postgres_sql::statements::lock_writes::RowAccess;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::{BTreeMap, BTreeSet};

pub fn compile(tables: &[String], enabled: bool) -> anyhow::Result<BTreeSet<String>> {
    anyhow::ensure!(
        !enabled || !tables.is_empty(),
        "{RULE_ID}: {LOOKUP_INSERT_BEFORE_READ} requires lookupTables"
    );
    tables
        .iter()
        .map(|table| {
            parse_relation_identity(table)
                .ok_or_else(|| anyhow::anyhow!("{RULE_ID}: invalid lookupTables entry {table:?}"))
        })
        .collect()
}

pub fn findings(
    tables: &BTreeSet<String>,
    statements: &[SqlStatementFileFacts],
    embedded: &EmbeddedSqlFileFacts,
    file: &str,
) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    let mut steps = BTreeMap::new();
    for fact in statements {
        if let Some(location) = &fact.variant_locations {
            steps
                .entry(location.call_index)
                .and_modify(|step| *step = None)
                .or_insert(fact.lookup_step.as_ref());
        }
    }
    let mut calls: Vec<_> = embedded.calls.iter().enumerate().collect();
    calls.sort_by_key(|(_, call)| (call.execution_range.1, call.execution_range.0));
    let mut previous_insert = BTreeMap::new();
    for (index, call) in calls {
        if call.execution_scope == 0 {
            continue;
        }
        let previous = previous_insert.remove(&call.execution_scope);
        let Some(step) = steps.get(&index).copied().flatten() else {
            continue;
        };
        let relation = step.row.relation.as_deref().unwrap_or_default();
        if !tables.contains(relation) || !call.execution_awaited {
            continue;
        }
        let Some(key) = stable_key(&step.row, call) else {
            continue;
        };
        if step.insert && call.execution_unconditional {
            previous_insert.insert(call.execution_scope, (relation, key, call));
            continue;
        }
        if step.insert {
            continue;
        }
        let Some((old_relation, old_key, insert)) = previous else {
            continue;
        };
        if old_relation != relation
            || old_key != key
            || insert.callee != call.callee
            || insert.transaction_id != call.transaction_id
            || insert.caller_transaction_id != call.caller_transaction_id
            || insert.execution_range.1 >= call.execution_range.0
        {
            continue;
        }
        findings.push(finding(
            file,
            insert.line.max(1) as usize,
            "This lookup inserts before reading the same key. Read first and insert on a miss to avoid a write attempt for an existing key.",
            LOOKUP_INSERT_BEFORE_READ,
        ));
    }
    findings
}

fn stable_key<'a>(row: &'a RowAccess, call: &EmbeddedSqlCall) -> Option<(&'a str, String)> {
    if let Some((column, at)) = &row.recovered_key {
        if call.bound_value_sql != call.sql_text {
            return None;
        }
        let identity = call
            .bound_value_origins
            .iter()
            .find_map(|&(line, column, identity)| ((line, column) == *at).then_some(identity))?;
        return Some((column, format!("binding:{identity}")));
    }
    let (column, key) = row.key.as_ref()?;
    if let Some(parameter) = key.strip_prefix('$') {
        let index = parameter.parse::<usize>().ok()?.checked_sub(1)?;
        if call.stable_prelock_parameters.get(index).copied() != Some(true) {
            return None;
        }
        let value = call.bound_parameters.get(index)?.as_deref()?;
        return (!value.eq_ignore_ascii_case("literal:null"))
            .then(|| (column.as_str(), value.to_string()));
    }
    (!key.starts_with(['?', ':']) && !key.eq_ignore_ascii_case("null"))
        .then(|| (column.as_str(), format!("literal:{key}")))
}
