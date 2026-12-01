use super::{scan::finding, CompiledOptions, RULE_ID, UNION_ARM_PER_ITEM};
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::embedded::CallSqlFragment;
use crate::codebase::postgres::{EmbeddedSqlFileFacts, SqlObligationVerdict, SqlVerdictStatus};
use crate::codebase::rules::PostgresFindings;
use sqlparser::ast::{SetExpr, SetOperator, SetQuantifier, Statement};
use std::collections::{BTreeMap, BTreeSet};

const MESSAGE: &str = "A loop adds one UNION ALL arm per item. Use = ANY($1) when duplicates do not matter, or preserve duplicate inputs with unnest($1) and CROSS JOIN LATERAL.";
const UNKNOWN: &str = "loop-appended SQL is not statically recoverable for shape policy";

pub(super) fn record(
    file: &str,
    facts: &EmbeddedSqlFileFacts,
    opts: &CompiledOptions,
    context: &dyn SqlFactContext,
    source: Option<&str>,
    findings: &mut PostgresFindings,
) {
    if facts.runtime_loop_appends.is_empty() {
        return;
    }
    let executed_sites = executor_lines(facts);
    // Appends consumed by the same executors form one statement, so parse them joined.
    let mut groups: BTreeMap<&Vec<u32>, Vec<&CallSqlFragment>> = BTreeMap::new();
    for fragment in &facts.runtime_loop_appends {
        let lines = fragment
            .append_site
            .and_then(|site| executed_sites.get(&site));
        if let Some(lines) = lines {
            groups.entry(lines).or_default().push(fragment);
        }
    }
    let mut found_lines = BTreeSet::new();
    for (lines, fragments) in groups {
        let (hidden, active): (Vec<u32>, Vec<u32>) = lines
            .iter()
            .partition(|line| source.is_some_and(|source| suppressed(source, **line)));
        let unknown = fragments
            .iter()
            .find(|fragment| fragment.sql.trim().is_empty());
        let joined: String = fragments
            .iter()
            .map(|fragment| fragment.sql.as_str())
            .collect();
        let line = unknown
            .or_else(|| fragments.iter().find(|fragment| has_union(&fragment.sql)))
            .unwrap_or(&fragments[0])
            .line
            .max(1) as usize;
        // A finding on a suppressed executor line lets the generic directive filter drop it.
        let reports = hidden
            .iter()
            .map(|line| *line as usize)
            .chain((!active.is_empty()).then_some(line));
        let site = fragments[0].append_site.unwrap_or_default();
        match union_all_arm(&joined).filter(|_| unknown.is_none()) {
            Some(true) => {
                for report in reports.filter(|report| found_lines.insert(*report)) {
                    findings.push(finding(file, report, MESSAGE, UNION_ARM_PER_ITEM));
                }
            }
            None => {
                for report in reports {
                    if active.is_empty() {
                        record_hidden(file, report, opts, findings);
                    } else {
                        record_unknown(file, report, site, opts, context, findings);
                    }
                }
            }
            Some(false) => {}
        }
    }
}

fn has_union(sql: &str) -> bool {
    sql.to_ascii_uppercase().contains("UNION")
}

fn record_hidden(file: &str, line: usize, opts: &CompiledOptions, findings: &mut PostgresFindings) {
    if opts.fail_unanalyzable {
        findings.push(finding(file, line, UNKNOWN, UNION_ARM_PER_ITEM));
    }
}

fn record_unknown(
    file: &str,
    line: usize,
    site: u32,
    opts: &CompiledOptions,
    context: &dyn SqlFactContext,
    findings: &mut PostgresFindings,
) {
    let reason = UNKNOWN;
    if opts.fail_unanalyzable {
        findings.push(finding(file, line, reason, UNION_ARM_PER_ITEM));
    }
    if opts.advise_unanalyzable {
        context.record_sql_advisory(SqlObligationVerdict {
            profile: opts.embedded.clone(),
            rule: RULE_ID.into(),
            application: None,
            subcheck: UNION_ARM_PER_ITEM.into(),
            file: file.into(),
            span: (site, site.saturating_add(1)),
            status: SqlVerdictStatus::Abstain,
            advisory: true,
            evidence: None,
            known_prefix: None,
            helper_lines: Vec::new(),
            residual_reasons: vec![reason.into()],
        });
    }
}

fn suppressed(source: &str, line: u32) -> bool {
    crate::codebase::ts_source::matching_disable_directive(source, Some(line), RULE_ID).is_some()
}

fn executor_lines(facts: &EmbeddedSqlFileFacts) -> BTreeMap<u32, Vec<u32>> {
    let mut sites: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for (span, fragments) in &facts.call_fragments {
        let Some(index) = facts.call_spans.iter().position(|call| call == span) else {
            continue;
        };
        for site in fragments.iter().filter_map(|fragment| fragment.append_site) {
            sites.entry(site).or_default().push(facts.calls[index].line);
        }
    }
    for call in &facts.calls {
        for site in call
            .variants
            .iter()
            .flat_map(|variant| &variant.append_sites)
        {
            sites.entry(*site).or_default().push(call.line);
        }
    }
    sites
}

fn union_all_arm(fragment: &str) -> Option<bool> {
    if fragment.trim().is_empty() {
        return None;
    }
    let Ok(statements) =
        no_mistakes_postgres_sql::parse_postgres_sql(&format!("SELECT NULL {fragment}"))
    else {
        return None;
    };
    let [Statement::Query(query)] = statements.as_slice() else {
        return None;
    };
    let mut body = query.body.as_ref();
    while let SetExpr::SetOperation {
        op,
        set_quantifier,
        left,
        ..
    } = body
    {
        if *op == SetOperator::Union && *set_quantifier == SetQuantifier::All {
            return Some(true);
        }
        body = left;
    }
    Some(false)
}
