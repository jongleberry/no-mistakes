use super::redundancy::{describe_index, is_redundant_prefix, LiveIndex};
use super::{CompiledOptions, RULE_ID};
use no_mistakes_rule_kernel::finding::RuleFinding;

use super::allow::CaseGroups;
use super::findings::{finding, stale_allowlist};
use crate::codebase::postgres::collect_prepared_schema_facts;
use crate::codebase::ts_source::SourceStore;
use anyhow::Context;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[path = "scan/drops.rs"]
mod drops;
use drops::{live_indexes, named_drops};

pub(super) fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &SourceStore,
    facts: &crate::codebase::check_facts::CheckFactMap,
) -> anyhow::Result<Vec<RuleFinding>> {
    let facts = collect_prepared_schema_facts(root, files, &opts.schema, facts)
        .context(format!("{RULE_ID} failed to collect PostgreSQL facts"))?;
    let facts: Vec<_> = facts.into_iter().map(|file| file.ddl_facts()).collect();
    let index_drops = named_drops(root, &facts, |file| &file.dropped_indexes);
    let table_drops = named_drops(root, &facts, |file| &file.dropped_tables);
    let indexes = live_indexes(root, &facts, &index_drops, &table_drops);
    let groups = CaseGroups::collect(indexes.values().flatten().map(|live| live.index));
    let mut used = BTreeSet::new();
    let mut findings = super::migration_definitions::scan(root, &facts, opts);
    for table_indexes in indexes.values() {
        findings.extend(scan_table(
            root,
            table_indexes,
            opts,
            sources,
            &groups,
            &mut used,
        ));
    }
    let checked = facts
        .iter()
        .filter(|file| file.unanalyzable_statements.is_empty())
        .map(|file| file.path.clone())
        .collect::<Vec<_>>();
    let scope = super::super::allow_audit::CheckedScope::new(root, Some(sources), &checked);
    if !opts.schema.sql_include.is_empty()
        && opts
            .schema
            .sql_include
            .iter()
            .all(|pattern| scope.glob(pattern))
    {
        findings.extend(stale_allowlist(opts, &used, &groups));
    }
    Ok(findings)
}

fn scan_table(
    root: &Path,
    table_indexes: &[LiveIndex<'_>],
    opts: &CompiledOptions,
    sources: &SourceStore,
    groups: &CaseGroups,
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
            Ok(source) => source.to_string(),
            Err(error) => {
                findings.push(super::super::source_access::read_failure(
                    root,
                    shorter.path,
                    RULE_ID,
                    &error,
                ));
                continue;
            }
        };
        if directive_on_line(&source, shorter.index.line, &opts.allow_directive) {
            continue;
        }
        let raw_name = shorter.index.raw_name.as_deref().unwrap_or(name);
        let key = format!("{}.{}", shorter.index.table_name, raw_name);
        if opts.record_allowed_sql_index(shorter.index, name, &key, groups, used) {
            continue;
        }
        let (key, note) = groups
            .allow_target(shorter.index, name)
            .map_or((key, String::new()), |target| {
                let note = format!(
                    "{}; allow it as {target}",
                    groups.ambiguity_note(shorter.index)
                );
                (target, note)
            });
        findings.push(finding(
            &shorter.rel,
            shorter.index.line.max(1),
            format!(
                "{key}: redundant index — its columns are a strict prefix of {} with the same predicate; drop it{note}",
                describe_index(longer.index)
            ),
            &key,
        ));
    }
    findings
}

pub(super) fn directive_on_line(source: &str, line: usize, directive: &str) -> bool {
    !directive.is_empty()
        && line != 0
        && source
            .lines()
            .nth(line - 1)
            .is_some_and(|text| text.contains("--") && text.contains(directive))
}
