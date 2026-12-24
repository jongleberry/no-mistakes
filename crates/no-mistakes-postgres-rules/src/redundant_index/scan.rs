use super::findings::{finding, stale_allowlist};
use super::redundancy::{describe_index, is_redundant_prefix, LiveIndex};
use super::{Options, RULE_ID};
use no_mistakes_postgres_sql::SqlSchemaFileFacts;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::source_access::{read_failure, RuleSources};
use std::collections::BTreeSet;
use std::path::Path;

mod drops;
use drops::{live_indexes, named_drops};

pub fn evaluate(
    root: &Path,
    facts: &[&SqlSchemaFileFacts],
    sources: &impl RuleSources,
    opts: &Options,
    audit_stale_allowlist: bool,
) -> Vec<RuleFinding> {
    let facts: Vec<_> = facts.iter().map(|file| file.ddl_facts()).collect();
    let index_drops = named_drops(root, &facts, |file| &file.dropped_indexes);
    let table_drops = named_drops(root, &facts, |file| &file.dropped_tables);
    let indexes = live_indexes(
        root,
        &facts,
        &index_drops,
        &table_drops,
        &opts.default_schema,
    );
    let mut used = BTreeSet::new();
    let mut findings = super::migration_definitions::scan(root, &facts, opts);
    for table_indexes in indexes.values() {
        findings.extend(scan_table(root, table_indexes, opts, sources, &mut used));
    }
    if audit_stale_allowlist {
        findings.extend(stale_allowlist(opts, &used));
    }
    findings
}

fn scan_table(
    root: &Path,
    table_indexes: &[LiveIndex<'_>],
    opts: &Options,
    sources: &impl RuleSources,
    used: &mut BTreeSet<String>,
) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    for shorter in table_indexes {
        let Some(name) = shorter.index.name.as_deref() else {
            continue;
        };
        let Some(longer) = table_indexes
            .iter()
            .find(|candidate| is_redundant_prefix(shorter, candidate))
        else {
            continue;
        };
        let source = match sources.read_source_path(shorter.path) {
            Ok(source) => source,
            Err(error) => {
                findings.push(read_failure(root, shorter.path, RULE_ID, &error));
                continue;
            }
        };
        if directive_on_line(&source, shorter.index.line, &opts.allow_directive) {
            continue;
        }
        let table = shorter.index.table_identity.as_deref();
        if table.is_some_and(|table| opts.record_allowed_sql_index(table, name, used)) {
            continue;
        }
        let key = match table {
            Some(table) => format!("{table}.{name}"),
            None => {
                let raw_name = shorter.index.raw_name.as_deref().unwrap_or(name);
                format!("{}.{raw_name}", shorter.index.table_name)
            }
        };
        findings.push(finding(
            &shorter.rel,
            shorter.index.line.max(1),
            format!(
                "{key}: redundant index — its columns are a strict prefix of {} with the same predicate; drop it",
                describe_index(longer.index)
            ),
            &key,
        ));
    }
    findings
}

pub fn directive_on_line(source: &str, line: usize, directive: &str) -> bool {
    !directive.is_empty()
        && line != 0
        && source
            .lines()
            .nth(line - 1)
            .is_some_and(|text| text.contains("--") && text.contains(directive))
}
