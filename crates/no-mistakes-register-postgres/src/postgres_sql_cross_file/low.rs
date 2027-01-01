//! Conservative syntax tier shared by SQL identifier policy adopters.
use super::{compile, Options};
use crate::CheckFactMapPostgresExt as _;
use crate::CheckFileFactsPostgresExt as _;
use no_mistakes_core::codebase::check_facts::{CheckFactMap, SqlFactContext};

use anyhow::Result;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use std::path::Path;

mod recovered;
use recovered::classify;

pub(crate) fn check(
    root: &Path,
    config: &NoMistakesConfig,
    application: &RuleDef,
    index: usize,
    facts: &CheckFactMap,
    rule_id: &str,
) -> Result<Vec<RuleFinding>> {
    let options: Options = application.try_rule_options()?;
    let options = compile(rule_id, &options)?;
    let filter = super::super::path_filter::RulePathFilter::new(root, config, application)?;
    let policy = config.effective_rule_analysis(application)?;
    let context = facts.for_sql_application(index, application.name.as_deref());
    let local_index = application
        .resolved_application_index
        .map(|index| index.saturating_sub(1))
        .unwrap_or_else(|| {
            config
                .rule_applications(rule_id)
                .iter()
                .position(|rule| std::ptr::eq(*rule, application))
                .unwrap_or(index)
        });
    let application_key =
        crate::postgres::sql_identifier_syntax::helper_recovery::ApplicationKey::new(
            &options.embedded,
            rule_id,
            local_index,
        );
    let observer = no_mistakes_core::diagnostics::current();
    let batches = facts
        .files()
        .par_iter()
        .map(|path| -> Result<Vec<RuleFinding>> {
            let mut findings = Vec::new();
            let rel = relative_slash_path(root, path);
            if !options.includes(&rel) || !filter.is_match(path) {
                return Ok(findings);
            }
            let Some(file) = facts.ts.get(path) else {
                anyhow::bail!("{rule_id}: prepared facts are missing for {rel}");
            };
            let calls = file
                .postgres()
                .sql_identifier_syntax
                .calls_for(&application_key);
            let calls = if let Some(calls) = calls {
                calls
            } else if file.parse_error.is_some() || file.ts.parse_error.is_some() {
                // Parser diagnostics are authoritative; a malformed unrelated file
                // supplies no proof that a configured SQL executor exists.
                return Ok(findings);
            } else {
                anyhow::bail!(
                    "{rule_id}: prepared low-effort SQL syntax projection is missing for {rel}"
                );
            };
            for call in calls {
                if let Some(observer) = &observer {
                    observer.increment("postgres.sql_identifier.low.calls", 1);
                }
                let (sources, unknown) =
                    classify(&call.input, rule_id, file, &application_key, call.span);
                let proof = super::LowProof {
                    sources: &sources,
                    unknown,
                    rule_id,
                    policy: policy.unanalyzable,
                };
                proof.append_findings(
                    &mut findings,
                    root,
                    path,
                    call.line,
                    super::super::postgres_no_unbounded_sql_identifier::diagnostic_message,
                );
                if unknown && config.baseline_ratchet.is_some() {
                    facts.record_low_sql_gap(path, call, &options.embedded);
                }
                if let Some(context) = &context {
                    context.record_sql_verdict(proof.verdict(&options.embedded, &rel, call.span));
                }
            }
            Ok(findings)
        })
        .collect::<Vec<_>>();
    let mut findings = Vec::new();
    for batch in batches {
        findings.extend(batch?);
    }
    super::super::sort_findings(&mut findings);
    Ok(findings)
}
#[cfg(test)]
mod tests;
