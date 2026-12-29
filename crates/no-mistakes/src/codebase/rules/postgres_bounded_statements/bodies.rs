use super::{CompiledOptions, RULE_ID};
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::{SqlObligationVerdict, SqlVerdictStatus};
pub(super) use no_mistakes_postgres_rules::bounded_statements::BodyPolicy as Policy;

pub(in crate::codebase) fn body_bounds_requested(
    options: &crate::config::v2::schema::RuleOptions,
) -> bool {
    policy(options).is_some_and(|policy| policy != Policy::Ignore)
}

pub(in crate::codebase) fn body_advice_requested(
    options: &crate::config::v2::schema::RuleOptions,
) -> bool {
    policy(options) == Some(Policy::Advise)
}

fn policy(options: &crate::config::v2::schema::RuleOptions) -> Option<Policy> {
    options
        .get("materializedBodies")
        .and_then(|value| value.decode().ok())
}

pub(super) fn advise(
    facts: &dyn SqlFactContext,
    opts: &CompiledOptions,
    subcheck: &str,
    file: &str,
    source: Option<&str>,
    line: usize,
    message: &str,
) {
    let start = source
        .unwrap_or_default()
        .split_inclusive('\n')
        .take(line.saturating_sub(1))
        .map(str::len)
        .sum::<usize>() as u32;
    facts.record_sql_advisory(SqlObligationVerdict {
        profile: opts.embedded.clone(),
        rule: RULE_ID.into(),
        application: None,
        subcheck: subcheck.into(),
        file: file.into(),
        span: (start, start),
        status: SqlVerdictStatus::Violation,
        advisory: true,
        evidence: None,
        known_prefix: None,
        helper_lines: Vec::new(),
        residual_reasons: vec![message.into()],
    });
}

pub(super) fn finish(
    facts: &dyn SqlFactContext,
    opts: &CompiledOptions,
    root: &std::path::Path,
    sources: &crate::codebase::ts_source::SourceStore,
    mut findings: crate::codebase::rules::PostgresFindings,
    advice: crate::codebase::rules::PostgresFindings,
    redundant: super::redundant_allow::Plan,
) -> crate::codebase::rules::PostgresFindings {
    let advice_sites = (!advice.0.is_empty()).then(|| {
        advice
            .0
            .iter()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>()
    });
    findings.extend(advice);
    findings.sort();
    let mut findings = crate::codebase::rules::PostgresFindings(redundant.allow.apply_with(
        findings.0,
        |located| &located.finding,
        crate::codebase::rules::LocatedRuleFinding::from,
        &redundant.consumed,
    ));
    if let Some(advice_sites) = advice_sites {
        findings.0.retain(|located| {
            if !advice_sites.contains(located) {
                return true;
            }
            let finding = &located.finding;
            let source = no_mistakes_rule_kernel::source_access::read_language_source(
                sources,
                &no_mistakes_invocation::RepoPath::resolve_native_path(
                    root,
                    std::path::Path::new(&finding.file),
                ),
            );
            let prefix = format!("{}:{}: ", finding.file, finding.line);
            advise(
                facts,
                opts,
                "materialized-body",
                &finding.file,
                source.as_deref(),
                finding.line,
                finding
                    .message
                    .strip_prefix(&prefix)
                    .unwrap_or(&finding.message),
            );
            false
        });
    }
    findings.extend(redundant.findings);
    findings.sort();
    findings
}
