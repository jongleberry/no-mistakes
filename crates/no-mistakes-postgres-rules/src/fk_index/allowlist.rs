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
    has_directive(source, line, directive, "--")
}

pub(super) fn has_directive(source: &str, line: usize, directive: &str, marker: &str) -> bool {
    if directive.is_empty() || line == 0 {
        return false;
    }
    source.lines().nth(line - 1).is_some_and(|text| {
        text.split_once(marker)
            .is_some_and(|(_, comment)| comment.contains(directive))
    })
}

pub(super) fn stale_allowlist(opts: &Options, used: &UsedEntries) -> Vec<RuleFinding> {
    let lists = [
        ("allowedColumns", &opts.allowed_columns, &used.columns),
        ("allowedTables", &opts.allowed_tables, &used.tables),
    ];
    lists
        .into_iter()
        .flat_map(|(option, entries, used)| {
            entries
                .iter()
                .filter(|(entry, _)| !used.contains(*entry))
                .map(move |(entry, index)| opts.config.stale(RULE_ID, option, *index, entry))
        })
        .collect()
}
