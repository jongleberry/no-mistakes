use super::{CompiledOptions, RULE_ID};
use crate::postgres::sql_identifier_syntax::SqlCall;
use crate::CheckFactMapPostgresExt as _;
use crate::CheckFileFactsPostgresExt as _;
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::{CheckFactMap, SqlFactContext};
use no_mistakes_core::codebase::rules::PostgresFindings;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::schema::RuleDef;
use std::path::{Path, PathBuf};

mod cache;
mod inputs;
mod ownership;

use no_mistakes_postgres_rules::no_offset::low::unknown;

pub(super) fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    facts: &CheckFactMap,
    index: usize,
    rule: &RuleDef,
    sources: &SourceStore,
) -> Result<PostgresFindings> {
    let application = facts.for_sql_application_with_advice(index, rule.name.as_deref());
    let context: &dyn SqlFactContext = &application;
    let sql_files = files
        .iter()
        .filter(|file| file.extension().is_some_and(|extension| extension == "sql"))
        .cloned()
        .collect::<Vec<_>>();
    let mut findings = super::scan::scan(root, opts, &sql_files, context, sources)?;
    let key = crate::postgres::sql_identifier_syntax::helper_recovery::ApplicationKey::new(
        &opts.embedded,
        RULE_ID,
        index,
    );
    let owners = ownership::Owners::new(files, facts, &key, sources)?;
    let observer = no_mistakes_core::diagnostics::current();
    for path in files
        .iter()
        .filter(|file| !file.extension().is_some_and(|extension| extension == "sql"))
    {
        let rel = relative_slash_path(root, path);
        let file = facts
            .ts
            .get(path)
            .ok_or_else(|| anyhow::anyhow!("{RULE_ID}: prepared facts missing for {rel}"))?;
        let calls = file.postgres().sql_identifier_syntax.calls_for(&key);
        let Some(calls) = calls else {
            if file.parse_error.is_some() || file.ts.parse_error.is_some() {
                continue;
            }
            anyhow::bail!("{RULE_ID}: prepared low-effort SQL syntax projection missing for {rel}");
        };
        let source = sources.read_source_path(path)?;
        let mut ordinal = 0;
        let literals = cache::literals(file, facts, path, &source);
        for call in calls {
            if let Some(observer) = &observer {
                observer.increment("postgres.no_offset.low.calls", 1);
            }
            let outcome = inputs::Inputs {
                root,
                path,
                rel: &rel,
                source: &source,
                literals,
                owners: &owners,
            }
            .evaluate(call, &key, &mut ordinal, &mut findings);
            if outcome.unknown || outcome.invalid {
                facts.record_low_sql_gap(path, call, &opts.embedded);
            }
            if outcome.unknown && opts.fail_unanalyzable {
                let reason = if outcome.invalid {
                    no_mistakes_postgres_engine::SqlResidualReason::InvalidSql
                } else {
                    no_mistakes_postgres_engine::SqlResidualReason::OpaqueSqlTail
                };
                findings.push(crate::query_gap::record(
                    context,
                    call.span,
                    reason,
                    unknown(&rel, call.line),
                ));
            }
            if !context.wants_sql_verdicts() && !(outcome.unknown && opts.advise_unanalyzable) {
                continue;
            }
            let verdict = outcome.verdict(opts, &rel, call.span);
            if context.wants_sql_verdicts() {
                context.record_sql_verdict(verdict);
            } else {
                context.record_sql_advisory(verdict);
            }
        }
    }
    findings.sort();
    Ok(findings)
}
