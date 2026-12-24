//! Exemptions written next to a foreign key or in the rule's options.
use super::{Options, RULE_ID};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct UsedEntries {
    pub(super) columns: BTreeSet<String>,
    pub(super) tables: BTreeSet<String>,
}

pub fn directive_on_line(source: &str, line: usize, directive: &str) -> bool {
    if directive.is_empty() || line == 0 {
        return false;
    }
    source
        .lines()
        .nth(line - 1)
        .is_some_and(|text| text.contains("--") && text.contains(directive))
}

pub(super) fn stale_allowlist(opts: &Options, used: &UsedEntries) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    for column in &opts.allowed_columns {
        if used.columns.contains(column) {
            continue;
        }
        findings.push(stale("allowedColumns", column));
    }
    for table in &opts.allowed_tables {
        if used.tables.contains(table) {
            continue;
        }
        findings.push(stale("allowedTables", table));
    }
    findings
}

fn stale(kind: &str, entry: &str) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: entry.to_string(),
        line: 1,
        message: format!("stale postgres-fk-index {kind} entry: {entry}"),
        import: None,
        target: Some(entry.to_string()),
    }
}
