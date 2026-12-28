use super::findings::{finding, stale_allowlist};
use super::redundancy::{describe_index, is_redundant_prefix, Coverage, LiveIndex};
use super::{Options, RULE_ID};
use no_mistakes_postgres_sql::SqlSchemaFileFacts;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::source_access::{read_failure, RuleSources};
use std::cell::OnceCell;
use std::collections::BTreeSet;
use std::path::Path;

mod drops;
mod equal;
use drops::{live_indexes, named_drops};

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Comparison {
    Known(Coverage),
    Unknown,
    Expression,
    Predicate,
}

fn unbound_predicate(a: &LiveIndex<'_>, b: &LiveIndex<'_>) -> bool {
    a.index.unbound_predicate_call || b.index.unbound_predicate_call
}

pub fn evaluate(
    root: &Path,
    facts: &[&SqlSchemaFileFacts],
    sources: &impl RuleSources,
    opts: &Options,
    audit_stale_allowlist: bool,
) -> Vec<RuleFinding> {
    evaluate_with_gaps(
        root,
        facts,
        sources,
        opts,
        audit_stale_allowlist,
        |gap, _| Some(gap),
    )
}

/// Let the caller route uncertain comparisons while the source is available.
/// Read failures and stale allowlist entries remain independent findings.
pub fn evaluate_with_gaps(
    root: &Path,
    facts: &[&SqlSchemaFileFacts],
    sources: &impl RuleSources,
    opts: &Options,
    audit_stale_allowlist: bool,
    route_gap: impl Fn(RuleFinding, &str) -> Option<RuleFinding>,
) -> Vec<RuleFinding> {
    let facts: Vec<_> = facts.iter().map(|file| file.ddl_facts()).collect();
    let index_drops = named_drops(root, &facts, |file| &file.dropped_indexes);
    let table_drops = named_drops(root, &facts, |file| &file.dropped_tables);
    let mut used = BTreeSet::new();
    // Repeated definitions require a known session namespace. Equal-key
    // candidates instead have to survive the schema projection as well.
    let replay = OnceCell::new();
    let analysis =
        || replay.get_or_init(|| super::migration_definitions::scan(root, &facts, opts, true));
    let state = OnceCell::new();
    let resolve = |candidate: &LiveIndex<'_>| {
        let proven = analysis().creation_proven(candidate)?;
        let state = state.get_or_init(|| equal::project(root, &facts, opts.migration_runner));
        equal::resolve(state, candidate, proven)
    };
    let indexes = live_indexes(
        root,
        &facts,
        &index_drops,
        &table_drops,
        &opts.default_schema,
        &resolve,
    );
    let mut redundant = Vec::new();
    for table_indexes in indexes.values() {
        redundant.extend(scan_table(
            root,
            table_indexes,
            opts,
            sources,
            &mut used,
            &route_gap,
            &resolve,
        ));
    }
    let mut findings = if opts.detect_repeated_definitions {
        super::migration_definitions::scan(root, &facts, opts, false).findings
    } else {
        Vec::new()
    };
    findings.extend(redundant);
    if audit_stale_allowlist {
        findings.extend(stale_allowlist(opts, &used));
    }
    findings
}

fn scan_table<'s>(
    root: &Path,
    table_indexes: &[(LiveIndex<'_>, bool)],
    opts: &Options,
    sources: &impl RuleSources,
    used: &mut BTreeSet<String>,
    route_gap: &impl Fn(RuleFinding, &str) -> Option<RuleFinding>,
    resolve: &impl Fn(&LiveIndex<'_>) -> Option<equal::Resolved<'s>>,
) -> Vec<RuleFinding> {
    let mut findings = Vec::new();
    for (shorter, dropped) in table_indexes {
        let Some(name) = shorter.index.name.as_deref() else {
            continue;
        };
        let Some((relation, longer)) = table_indexes
            .iter()
            .filter_map(|(candidate, candidate_dropped)| {
                if candidate.index.columns.len() > shorter.index.columns.len() {
                    let relation = if unbound_predicate(shorter, candidate) {
                        Comparison::Predicate
                    } else {
                        Comparison::Known(Coverage::Prefix)
                    };
                    return (!dropped
                        && !candidate_dropped
                        && is_redundant_prefix(shorter, candidate)
                        && !resolve(shorter).is_some_and(|index| index.protected))
                    .then_some((relation, candidate));
                }
                equal::compare(shorter, candidate, resolve).map(|relation| (relation, candidate))
            })
            .min_by(|a, b| a.0.cmp(&b.0))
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
        let Comparison::Known(relation) = relation else {
            let other = describe_index(longer.index);
            let message = if relation == Comparison::Predicate {
                format!("{key}: cannot verify predicate function equivalence with {other}")
            } else if relation == Comparison::Expression {
                format!("{key}: cannot verify expression key equivalence with {other}")
            } else {
                format!("{key}: SQL replay cannot verify whether this index and {other} survive on the same table")
            };
            let gap = finding(
                &shorter.rel,
                shorter.index.line.max(1),
                message,
                "unanalyzable",
            );
            findings.extend(route_gap(gap, &source));
            continue;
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
