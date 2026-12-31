//! Exemptions written next to a foreign key or in the rule's options.
use super::{
    history::{Decision, IndexVerdict},
    Options, RULE_ID,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::source_access::{reread_source, RuleSources};
use std::collections::BTreeSet;
use std::path::Path;

#[derive(Default)]
pub(super) struct UsedEntries {
    pub(super) columns: BTreeSet<String>,
    pub(super) tables: BTreeSet<String>,
}

pub fn directive_on_line(source: &str, line: usize, directive: &str) -> bool {
    has_directive(source, line, directive, "--")
}

fn has_directive(source: &str, line: usize, directive: &str, marker: &str) -> bool {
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

pub(super) fn allowed_by_comment(
    root: &Path,
    sources: &impl RuleSources,
    opts: &Options,
    decision: &Decision<'_>,
) -> bool {
    let directive_on = |file: &Path, line| {
        reread_source(sources, file).is_some_and(|source| {
            has_directive(
                &source,
                line,
                &opts.allow_directive,
                if file.extension().is_some_and(|ext| ext == "py") {
                    "#"
                } else {
                    "--"
                },
            )
        })
    };
    [Some(decision.fk.line), decision.fk.table_line]
        .into_iter()
        .flatten()
        .any(|line| directive_on(&decision.facts.path, line))
        || matches!(&decision.verdict, IndexVerdict::Missing(Some(at))
                if directive_on(&root.join(&at.file), at.line))
}
