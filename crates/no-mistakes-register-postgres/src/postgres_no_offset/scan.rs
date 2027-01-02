use super::{CompiledOptions, RULE_ID};
use crate::CheckFactMapPostgresExt as _;
use anyhow::Result;
use no_mistakes_core::codebase::check_facts::SqlFactContext;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_postgres_engine::no_offset::{sites, source_offset};
use no_mistakes_postgres_rules::no_offset::{finding, unanalyzable, uncertain, violates, Ordinals};
use std::path::{Path, PathBuf};

pub(super) fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    facts: &dyn SqlFactContext,
    sources: &no_mistakes_core::codebase::ts_source::SourceStore,
) -> Result<no_mistakes_core::codebase::rules::PostgresFindings> {
    let prepared = facts.prepared();
    let mut findings = no_mistakes_core::codebase::rules::PostgresFindings::default();
    let mut dedup = no_mistakes_core::codebase::rules::VariantFindingDedup::for_root(root, sources);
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
        if let Some(embedded) = embedded.filter(|_| facts.wants_sql_verdicts()) {
            crate::postgres::record_sql_policy_verdicts(
                crate::postgres::SqlPolicyVerdictContext {
                    facts,
                    embedded,
                    statements,
                },
                RULE_ID,
                &rel,
                &opts.embedded,
                &["offset".to_string()],
                opts.advise_unanalyzable,
                |_, _, statement| {
                    if violates(statement) {
                        crate::postgres::SqlBranchJudgment::violation(true)
                    } else {
                        crate::postgres::SqlBranchJudgment::clear()
                    }
                },
            );
        }
        let all_calls = no_mistakes_postgres_engine::no_offset::calls(embedded);
        if opts.fail_unanalyzable {
            // Calls without recovered text have no statement facts to pair below.
            findings.extend(
                all_calls
                    .clone()
                    .filter(|(_, _, call)| call.is_unanalyzable() && call.sql_text.is_none())
                    .map(|(file, index, call)| {
                        crate::query_gap::unread(facts, file, index, unanalyzable(&rel, &call))
                    }),
            );
        }
        let mut calls = all_calls.filter(|(_, _, call)| call.sql_text.is_some());
        let source = profile
            .is_some()
            .then(|| sources.read_source_path(path))
            .transpose()?;
        let mut ordinals = Ordinals::default();
        let mut native_cursor = 0;
        for statement in statements {
            if profile.is_none() && statement.parse_failed {
                if opts.advise_unanalyzable {
                    crate::native_sql_advice::record_parse_failures(
                        facts,
                        RULE_ID,
                        &opts.embedded,
                        &rel,
                        sources.read_source_path(path)?.as_ref(),
                        statement,
                    );
                }
                if opts.fail_unanalyzable {
                    for (site, line) in statement.parse_failure_sites() {
                        dedup.push(
                            &mut findings,
                            statement,
                            site,
                            None,
                            unparsed_offset_finding(&rel, line),
                        );
                    }
                }
            }
            let projected_call = calls.next();
            let call = projected_call.as_ref().map(|(_, _, call)| call.as_ref());
            let disabled_call = call.filter(|call| {
                let source = source.as_deref().unwrap();
                no_mistakes_core::codebase::ts_source::written_disable_directive(
                    source,
                    Some(call.line),
                    RULE_ID,
                )
                .is_some()
            });
            if let Some((file, index, call)) = projected_call
                .as_ref()
                .filter(|(_, _, call)| opts.fail_unanalyzable && uncertain(statement, call))
            {
                findings.push(crate::query_gap::unread(
                    facts,
                    file,
                    *index,
                    unanalyzable(&rel, call),
                ));
            } else if profile.is_some() && opts.fail_unanalyzable {
                for (site, line, _) in statement.unknown_explain_sites() {
                    let line = disabled_call.map_or(line, |call| call.line as usize);
                    dedup.push(
                        &mut findings,
                        statement,
                        site,
                        source.as_deref(),
                        unparsed_offset_finding(&rel, line),
                    );
                }
            }
            for (site, mut offset) in sites(statement) {
                let occurrence = ordinals.occurrence(source_offset(statement, &site));
                if let Some(call) = disabled_call {
                    offset.line = call.line as usize;
                }
                let sql = call.and_then(|call| call.sql_text.as_deref());
                let item = finding(&rel, &offset, occurrence);
                dedup.push_and_record(
                    &mut findings,
                    statement,
                    site,
                    source.as_deref(),
                    item,
                    |f| {
                        if let Some(sql) = sql {
                            prepared.record_baseline_offset(f, sql);
                        } else if rel.ends_with(".sql") {
                            prepared.record_baseline_native_offset(
                                f,
                                path,
                                (offset.line.max(1), offset.column.max(1)),
                                &mut native_cursor,
                            );
                        }
                    },
                );
            }
        }
        if let Some(profile) = profile {
            for fragment in prepared.postgres_fragments(path, profile)? {
                if !fragment.is_call_fallback() {
                    continue;
                }
                let suppressed = fragment.suppressed_executor_line(source.as_deref(), RULE_ID);
                for (site, mut offset) in sites(&fragment.statements) {
                    let position = fragment.fragment_source_position(source.as_deref(), site);
                    let occurrence = ordinals.occurrence(position);
                    offset.line = suppressed.unwrap_or_else(|| {
                        fragment.display_line(source.as_deref(), position, offset.line)
                    });
                    findings.push_at(finding(&rel, &offset, occurrence), position);
                }
            }
        }
    }
    findings.sort();
    Ok(findings)
}

fn unparsed_offset_finding(
    rel: &str,
    line: usize,
) -> no_mistakes_rule_kernel::finding::RuleFinding {
    let message = no_mistakes_postgres_engine::rule_options::unparsed_sql(&format!(
        "{rel}:{line}: SQL could not be analyzed for OFFSET"
    ));
    no_mistakes_rule_kernel::finding::RuleFinding {
        rule: RULE_ID.into(),
        file: rel.to_string(),
        line,
        message,
        target: Some("unanalyzable".into()),
        import: None,
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }
}
