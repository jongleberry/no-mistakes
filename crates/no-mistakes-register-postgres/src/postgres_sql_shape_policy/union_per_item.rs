use super::{scan::finding, CompiledOptions, RULE_ID, UNION_ARM_PER_ITEM};
use no_mistakes_core::codebase::check_facts::SqlFactContext;
use no_mistakes_core::codebase::postgres::embedded::CallSqlFragment;
use no_mistakes_core::codebase::postgres::{
    EmbeddedSqlFileFacts, SqlObligationVerdict, SqlVerdictStatus,
};
use no_mistakes_core::codebase::rules::PostgresFindings;
use no_mistakes_postgres_engine::rule_options::{unparsed_sql, unrecoverable_sql};
use no_mistakes_postgres_engine::sql_shape_policy::union::{
    executor_lines, partly_read, union_all_arm,
};
use std::collections::{BTreeMap, BTreeSet};

const MESSAGE: &str = "A loop adds one UNION ALL arm per item. Use = ANY($1) when duplicates do not matter, or preserve duplicate inputs with unnest($1) and CROSS JOIN LATERAL.";
const UNKNOWN: &str = "loop-appended SQL is not statically recoverable for shape policy";
const UNPARSED: &str = "loop-appended SQL could not be parsed on its own for shape policy";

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
                let (reason, message) = if unknown.is_some() || partly_read(facts, &fragments) {
                    (UNKNOWN, unrecoverable_sql(UNKNOWN))
                } else {
                    (UNPARSED, unparsed_sql(UNPARSED))
                };
                if opts.fail_unanalyzable {
                    for report in reports {
                        findings.push(finding(file, report, &message, UNION_ARM_PER_ITEM));
                    }
                }
                if opts.advise_unanalyzable && !active.is_empty() {
                    advise(file, site, reason, opts, context);
                }
            }
            Some(false) => {}
        }
    }
}

fn has_union(sql: &str) -> bool {
    sql.to_ascii_uppercase().contains("UNION")
}

fn advise(
    file: &str,
    site: u32,
    reason: &str,
    opts: &CompiledOptions,
    context: &dyn SqlFactContext,
) {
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

fn suppressed(source: &str, line: u32) -> bool {
    no_mistakes_core::codebase::ts_source::written_disable_directive(source, Some(line), RULE_ID)
        .is_some()
}
