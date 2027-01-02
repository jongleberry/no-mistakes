use super::{evaluator, RULE_ID};
use crate::native_sql_advice::{NativeSqlAdvice, NativeSqlAdviceCache};
use crate::postgres::statements::SqlFactSite;
use crate::postgres::SqlPolicyVerdictContext;
use crate::CheckFactMapPostgresExt as _;
use anyhow::Result;
use evaluator::{finding, unanalyzable_call, unparsed, CompiledOptions, ViewEvent};
use no_mistakes_core::codebase::check_facts::SqlFactContext;
use no_mistakes_core::codebase::rules::{PostgresFindings, VariantFindingDedup};
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use std::path::{Path, PathBuf};

pub(super) fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    facts: &dyn SqlFactContext,
    sources: &SourceStore,
) -> Result<PostgresFindings> {
    let prepared = facts.prepared();
    let views = evaluator::ViewReport::new(opts, |path| prepared.postgres_schema_catalog(path))?;
    let duplicate_check = [evaluator::DUPLICATE_CHECK.to_owned()];
    let view_check = [evaluator::CHECK.to_owned()];
    let mut findings = PostgresFindings::default();
    let mut dedup = VariantFindingDedup::for_root(root, sources);
    let mut view_advice =
        (opts.advise_unanalyzable && views.is_some()).then(NativeSqlAdviceCache::default);
    for path in files {
        let rel = relative_slash_path(root, path);
        let profile = (!rel.ends_with(".sql")).then_some(&opts.embedded);
        let statements = match prepared.postgres_statements(path, profile) {
            Ok(statements) => statements,
            Err(_) if rel.ends_with(".sql") && prepared.postgres().sql_source_not_found(path) => {
                continue
            }
            Err(error) => return Err(error),
        };
        let embedded = profile
            .map(|profile| prepared.embedded_sql(path, profile))
            .transpose()?;
        if let Some(embedded) =
            embedded.filter(|_| facts.wants_sql_verdicts() || opts.advise_unanalyzable)
        {
            crate::postgres::record_sql_policy_verdicts(
                SqlPolicyVerdictContext {
                    facts,
                    embedded,
                    statements,
                },
                RULE_ID,
                &rel,
                &opts.embedded,
                &duplicate_check,
                opts.advise_unanalyzable,
                |_, _, statement| evaluator::judge(statement),
            );
            if let Some(views) = &views {
                crate::postgres::record_sql_policy_verdicts(
                    SqlPolicyVerdictContext {
                        facts,
                        embedded,
                        statements,
                    },
                    RULE_ID,
                    &rel,
                    &opts.embedded,
                    &view_check,
                    false,
                    |_, _, statement| views.judge(statement),
                );
            }
        }
        if opts.fail_unanalyzable {
            if let Some(file) = embedded {
                for (index, call) in file.calls.iter().enumerate() {
                    if call.is_unanalyzable() {
                        findings.push(crate::query_gap::unread(
                            facts,
                            file,
                            index,
                            unanalyzable_call(&rel, call),
                        ));
                    }
                }
            }
        }
        let source = no_mistakes_core::codebase::rules::read_language_source(sources, path);
        for statement in statements {
            if let Some(views) = &views {
                views.report(&rel, statement, |event| match event {
                    ViewEvent::Finding(site, finding) => {
                        dedup.push(&mut findings, statement, site, source.as_deref(), finding);
                    }
                    ViewEvent::Advice(site, line, reason) => {
                        if let Some(advice) = view_advice.as_mut() {
                            let attributed =
                                dedup.attributed_advice_source(statement, site, RULE_ID);
                            let (file, line, text) = attributed.as_ref().map_or(
                                (rel.as_str(), line, source.as_deref().unwrap_or_default()),
                                |(file, line, source)| (file.as_str(), *line, source.as_ref()),
                            );
                            advice
                                .for_file(file, || NativeSqlAdvice::new(text))
                                .record_subcheck(
                                    &crate::native_sql_advice::CoreAdvisorySink(facts),
                                    RULE_ID,
                                    &opts.embedded,
                                    file,
                                    line,
                                    (evaluator::CHECK, &reason),
                                );
                        }
                    }
                });
            }
            if opts.advise_unanalyzable && profile.is_none() {
                crate::native_sql_advice::record_parse_failures(
                    facts,
                    RULE_ID,
                    &opts.embedded,
                    &rel,
                    source.as_deref().unwrap_or_default(),
                    statement,
                );
            }
            if opts.fail_unanalyzable {
                let before = findings.len();
                for (site, line) in statement.parse_failure_sites() {
                    dedup.push(
                        &mut findings,
                        statement,
                        site,
                        source.as_deref(),
                        unparsed(&rel, line),
                    );
                }
                crate::query_gap::invalid_since(facts, statement, &rel, &mut findings, before);
            }
            for (index, lookup) in statement.duplicate_keyed_lookups.iter().enumerate() {
                let site = SqlFactSite::DuplicateKeyedLookup(index);
                let (first_file, caller) =
                    lookup_origins(root, statement, index).unwrap_or_default();
                dedup.push(
                    &mut findings,
                    statement,
                    site,
                    source.as_deref(),
                    finding(&rel, lookup, first_file.as_deref(), caller),
                );
            }
        }
    }
    findings.sort();
    Ok(findings)
}

// Both SQL offsets can point at one fragment line, even though the query
// renders it twice. Retain the executor in that case to identify the query.
fn lookup_origins(
    root: &Path,
    statement: &crate::postgres::SqlStatementFileFacts,
    index: usize,
) -> Option<(Option<String>, Option<usize>)> {
    let locations = statement.variant_locations.as_ref()?;
    let origin = |site| {
        locations.position(site).map(|position| {
            (
                position.source_path.as_ref().unwrap_or(&statement.path),
                position.source_line,
            )
        })
    };
    let (first, first_line) = origin(SqlFactSite::DuplicateKeyedLookupFirst(index))?;
    let (second, line) = origin(SqlFactSite::DuplicateKeyedLookup(index))?;
    let first_file = (first != second).then(|| relative_slash_path(root, first));
    let caller = (first == second && second != &statement.path && first_line == line)
        .then_some(locations.original_call_line as usize);
    Some((first_file, caller))
}
