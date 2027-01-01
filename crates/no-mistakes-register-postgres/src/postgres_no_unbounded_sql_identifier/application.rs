use super::{
    closed, relative_slash_path, scan, sql_calls, CheckFactMap, DepGraph, Path, RuleFinding,
    TsFactLookup, RULE_ID,
};
use crate::postgres_sql_cross_file::{compile, Options};
use anyhow::Result;
use no_mistakes_core::codebase::rules::allow_audit::AllowAudit;
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::schema::RuleDef;
use no_mistakes_core::config::v2::NoMistakesConfig;

pub(super) fn check(
    root: &Path,
    config: &NoMistakesConfig,
    application: &RuleDef,
    index: usize,
    graph: &DepGraph,
    facts: &CheckFactMap,
    sources: Option<&SourceStore>,
) -> Result<Vec<RuleFinding>> {
    let opts: Options = application.try_rule_options()?;
    let opts = compile(RULE_ID, &opts)?;
    let filter = super::super::path_filter::RulePathFilter::new(root, config, application)?;
    let mut calls = sql_calls(root, &opts, facts);
    calls.sort_by(|left, right| (&left.file, left.span).cmp(&(&right.file, right.span)));
    let returns = closed::configured::prepare(&opts, graph, facts);
    let context = facts.for_sql_application_with_advice(index, application.name.as_deref());
    let analysis = Analysis {
        filter: &filter,
        policy: config.effective_rule_analysis(application)?.unanalyzable,
        context: &context,
    };
    let mut findings = scan(root, &opts, graph, facts, &calls, &returns, analysis);
    if opts.identifier_sources.is_empty() {
        return Ok(findings);
    }
    let Some(sources) = sources else {
        return Ok(findings);
    };
    let complete = sources
        .inventory()
        .paths()
        .iter()
        .filter(|path| {
            !opts.rust_sqlx_path(path)
                && opts.includes(&relative_slash_path(root, path))
                && filter.is_match(path)
        })
        .all(|path| {
            facts.get_ts_facts(path).is_some_and(|ts| {
                ts.parse_error.is_none()
                    && ts.operational_error.is_none()
                    && ts.value_flow.incomplete_reason.is_none()
            })
        });
    if !complete {
        return Ok(findings);
    }
    let audit = AllowAudit::new(
        root,
        config,
        application,
        Some(sources),
        "identifierSources",
        opts.identifier_sources.len(),
    );
    audit.usage.suppress(
        opts.identifier_sources
            .iter()
            .enumerate()
            .map(|(index, _)| returns.source_used(index)),
    );
    findings.extend(audit.finish(
        |_| true,
        |index| {
            let source = &opts.identifier_sources[index];
            source.module.as_ref().map_or_else(
                || source.name.clone(),
                |module| format!("{module}#{}", source.name),
            )
        },
    ));
    Ok(findings)
}

#[cfg(test)]
#[path = "application_usage_tests.rs"]
mod tests;

use no_mistakes_core::codebase::check_facts::SqlFactContext;
use no_mistakes_core::config::v2::Unanalyzable;
use no_mistakes_postgres_engine::{SqlObligationVerdict, SqlVerdictStatus};

pub(super) struct Analysis<'a> {
    pub(super) filter: &'a super::super::path_filter::RulePathFilter,
    pub(super) policy: Unanalyzable,
    pub(super) context: &'a dyn SqlFactContext,
}

impl Analysis<'_> {
    pub(super) fn unresolved(
        &self,
        root: &Path,
        opts: &super::super::postgres_sql_cross_file::CompiledOptions,
        call: &super::SqlCall<'_>,
        findings: &mut Vec<RuleFinding>,
    ) {
        self.unresolved_with_reason(
            root, opts, call, findings,
            "Cannot verify the helper's SQL identifier. Return only literal names or pass data as bind values.",
        );
    }

    pub(super) fn unresolved_mutated_row(
        &self,
        root: &Path,
        opts: &super::super::postgres_sql_cross_file::CompiledOptions,
        call: &super::SqlCall<'_>,
        findings: &mut Vec<RuleFinding>,
    ) {
        self.unresolved_with_reason(
            root, opts, call, findings,
            "Cannot verify the helper's SQL identifier because a shared Vitest row is written. Use independent rows, return only literal names, or pass data as bind values.",
        );
    }

    fn unresolved_with_reason(
        &self,
        root: &Path,
        opts: &super::super::postgres_sql_cross_file::CompiledOptions,
        call: &super::SqlCall<'_>,
        findings: &mut Vec<RuleFinding>,
        reason: &str,
    ) {
        if self.policy == Unanalyzable::Report {
            findings.push(super::finding(
                root,
                RULE_ID,
                &call.file,
                call.call.line,
                reason.into(),
                None,
                Some("identifier-provenance".into()),
            ));
        }
        let verdict = SqlObligationVerdict {
            profile: opts.embedded.clone(),
            rule: RULE_ID.into(),
            application: None,
            subcheck: "identifier-provenance".into(),
            file: relative_slash_path(root, &call.file),
            span: call.span,
            status: SqlVerdictStatus::Abstain,
            advisory: self.policy == Unanalyzable::Advise,
            evidence: None,
            known_prefix: None,
            helper_lines: Vec::new(),
            residual_reasons: vec![reason.to_string()],
        };
        if verdict.advisory {
            self.context.record_sql_advisory(verdict);
        } else {
            self.context.record_sql_verdict(verdict);
        }
    }
}
