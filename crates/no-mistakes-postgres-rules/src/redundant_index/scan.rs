use super::findings::{finding, stale_allowlist};
use super::redundancy::{coverage, describe_index, is_redundant_prefix, Coverage, LiveIndex};
use super::{Options, RULE_ID};
use no_mistakes_postgres_sql::{
    idents::{relation_suffix_name, truncate_identifier},
    SqlSchemaFileFacts,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::source_access::{read_failure, RuleSources};
use std::cell::OnceCell;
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
    // Replay lazily: only equal keys and repeated definitions need the
    // surviving creations after session changes, rollbacks and renames.
    let replay = OnceCell::new();
    let analysis = || replay.get_or_init(|| super::migration_definitions::scan(root, &facts, opts));
    if opts.detect_repeated_definitions {
        analysis();
    }
    let live = |candidate: &LiveIndex<'_>| analysis().is_live(candidate);
    let mut redundant = Vec::new();
    for table_indexes in indexes.values() {
        redundant.extend(scan_table(
            root,
            table_indexes,
            opts,
            sources,
            &mut used,
            &live,
        ));
    }
    let mut findings = replay.into_inner().unwrap_or_default().findings;
    findings.extend(redundant);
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
    live: &impl Fn(&LiveIndex<'_>) -> bool,
) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    for shorter in table_indexes {
        let Some(name) = shorter.index.name.as_deref() else {
            continue;
        };
        let Some((relation, longer)) = table_indexes
            .iter()
            .filter_map(|candidate| {
                if candidate.index.columns.len() > shorter.index.columns.len() {
                    return is_redundant_prefix(shorter, candidate)
                        .then_some((Coverage::Prefix, candidate));
                }
                let relation = coverage(shorter.index, candidate.index, false)?;
                // Several statements on one line can refer to the same
                // stored identifier even when their long names differ.
                if candidate.index.name.as_deref().is_some_and(|other| {
                    truncate_identifier(relation_suffix_name(other))
                        == truncate_identifier(relation_suffix_name(name))
                }) {
                    return None;
                }
                (live(shorter) && live(candidate)).then_some((relation, candidate))
            })
            .min_by_key(|(relation, _)| *relation)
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
        let description = match relation {
            Coverage::Prefix => "its columns are a strict prefix of",
            Coverage::Protected => "its keys are covered by",
            Coverage::Twin(_) => "its keys and included columns match",
        };
        findings.push(finding(
            &shorter.rel,
            shorter.index.line.max(1),
            format!(
                "{key}: redundant index — {description} {} with the same predicate; drop it",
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
