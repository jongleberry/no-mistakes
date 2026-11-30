use super::{scan::finding, CompiledOptions, RULE_ID, UNION_ARM_PER_ITEM};
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::{EmbeddedSqlFileFacts, SqlObligationVerdict, SqlVerdictStatus};
use crate::codebase::rules::PostgresFindings;
use sqlparser::ast::{SetExpr, SetOperator, SetQuantifier, Statement};
use std::collections::BTreeSet;

pub(super) fn record(
    file: &str,
    facts: &EmbeddedSqlFileFacts,
    opts: &CompiledOptions,
    context: &dyn SqlFactContext,
    findings: &mut PostgresFindings,
) {
    if facts.runtime_loop_appends.is_empty() {
        return;
    }
    let executed_sites: BTreeSet<_> = facts
        .call_fragments
        .values()
        .flatten()
        .filter_map(|fragment| fragment.append_site)
        .chain(facts.calls.iter().flat_map(|call| {
            call.variants
                .iter()
                .flat_map(|variant| variant.append_sites.iter().copied())
        }))
        .collect();
    let mut found_lines = BTreeSet::new();
    let mut unknown_sites = BTreeSet::new();
    for fragment in &facts.runtime_loop_appends {
        let Some(site) = fragment
            .append_site
            .filter(|site| executed_sites.contains(site))
        else {
            continue;
        };
        let line = fragment.line.max(1) as usize;
        match union_all_arm(&fragment.sql) {
            Some(true) if found_lines.insert(line) => findings.push(finding(
                file,
                line,
                "A loop adds one UNION ALL arm per item. Use = ANY($1) when duplicates do not matter, or preserve duplicate inputs with unnest($1) and CROSS JOIN LATERAL.",
                UNION_ARM_PER_ITEM,
            )),
            None if unknown_sites.insert(site) => {
                record_unknown(file, line, site, opts, context, findings);
            }
            _ => {}
        }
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
    let reason = "loop-appended SQL is not statically recoverable for shape policy";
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

fn union_all_arm(fragment: &str) -> Option<bool> {
    let Ok(statements) =
        no_mistakes_postgres_sql::parse_postgres_sql(&format!("SELECT NULL {fragment}"))
    else {
        return None;
    };
    let [Statement::Query(query)] = statements.as_slice() else {
        return None;
    };
    Some(matches!(
        query.body.as_ref(),
        SetExpr::SetOperation {
            op: SetOperator::Union,
            set_quantifier: SetQuantifier::All,
            ..
        }
    ))
}
