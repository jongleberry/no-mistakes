use super::{CompiledOptions, RULE_ID};
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::postgres::{
    recovered_sql_may_select, EmbeddedSqlCall, OffsetUse, SqlOffsetFact,
};
use crate::codebase::ts_source::relative_slash_path;
use crate::fx::FxHashMap;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub(super) fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    facts: &dyn SqlFactContext,
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<crate::codebase::rules::PostgresFindings> {
    let prepared = facts.prepared();
    let mut findings = crate::codebase::rules::PostgresFindings::default();
    let mut dedup = crate::codebase::rules::VariantFindingDedup::for_root(root, sources);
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
            crate::codebase::postgres::record_sql_policy_verdicts(
                crate::codebase::postgres::SqlPolicyVerdictContext {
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
                    if !statement.offset_uses.is_empty() {
                        crate::codebase::postgres::SqlBranchJudgment::violation(true)
                    } else {
                        crate::codebase::postgres::SqlBranchJudgment::clear()
                    }
                },
            );
        }
        let all_calls = embedded
            .into_iter()
            .flat_map(|file| file.calls.iter().enumerate())
            .flat_map(|(index, call)| {
                call.statement_calls()
                    .map(move |version| (index, !call.variants.is_empty(), version))
            });
        if opts.fail_unanalyzable {
            // Calls without recovered text have no statement facts to pair below.
            findings.extend(
                all_calls
                    .clone()
                    .filter(|(_, _, call)| call.is_unanalyzable() && call.sql_text.is_none())
                    .map(|(_, _, call)| unanalyzable(&rel, &call)),
            );
        }
        let mut calls = all_calls.filter(|(_, _, call)| call.sql_text.is_some());
        let source = profile
            .is_some()
            .then(|| sources.read_source_path(path))
            .transpose()?;
        let mut ordinal = 0;
        let mut native_cursor = 0;
        let mut variant_ordinals = FxHashMap::default();
        for statement in statements {
            let projected_call = calls.next();
            let call = projected_call.as_ref().map(|(_, _, call)| call.as_ref());
            // Only a verified prefix was recovered; an opaque tail could add OFFSET.
            let opaque_tail = opts.fail_unanalyzable && statement.offset_uses.is_empty();
            if let Some(call) = call.filter(|call| {
                opaque_tail
                    && call.is_unanalyzable()
                    && recovered_sql_may_select(call.sql_text.as_deref())
            }) {
                findings.push(unanalyzable(&rel, call));
            }
            let disabled_call = call.filter(|call| {
                let source = source.as_deref().unwrap();
                crate::codebase::ts_source::matching_disable_directive(
                    source,
                    Some(call.line),
                    RULE_ID,
                )
                .is_some()
            });
            for (offset_index, offset) in statement.offset_uses.iter().enumerate() {
                let site = crate::codebase::postgres::statements::SqlFactSite::Offset(offset_index);
                let pos = statement
                    .variant_locations
                    .as_ref()
                    .and_then(|loc| loc.position(site.clone()))
                    .and_then(|pos| pos.source_offset);
                let occurrence = offset_ordinal(&mut variant_ordinals, &mut ordinal, pos);
                let mut offset = *offset;
                if let Some(call) = disabled_call {
                    offset.line = call.line as usize;
                }
                let sql = call.and_then(|call| call.sql_text.as_deref());
                let item = finding(&rel, &offset, occurrence);
                dedup.push_and_record(&mut findings, statement, site, source.as_deref(), item, |f| {
                    if let Some(sql) = sql {
                        prepared.record_baseline_offset(f, sql);
                    } else if rel.ends_with(".sql") {
                        prepared.record_baseline_native_offset(
                            f, path, (offset.line.max(1), offset.column.max(1)), &mut native_cursor,
                        );
                    }
                });
            }
        }
        if let Some(profile) = profile {
            for fragment in prepared.postgres_fragments(path, profile)? {
                if !fragment.is_call_fallback() {
                    continue;
                }
                let suppressed = fragment.suppressed_executor_line(source.as_deref(), RULE_ID);
                for (index, offset) in fragment.statements.offset_uses.iter().enumerate() {
                    let position = fragment.fragment_source_position(
                        source.as_deref(),
                        crate::codebase::postgres::statements::SqlFactSite::Offset(index),
                    );
                    let occurrence = offset_ordinal(&mut variant_ordinals, &mut ordinal, position);
                    let mut offset = *offset;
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
fn offset_ordinal(
    ordinals: &mut FxHashMap<usize, usize>,
    ordinal: &mut usize,
    position: Option<usize>,
) -> usize {
    let mut add = || {
        *ordinal += 1;
        *ordinal
    };
    match position {
        Some(pos) => *ordinals.entry(pos).or_insert_with(add),
        None => add(),
    }
}

fn unanalyzable(file: &str, call: &EmbeddedSqlCall) -> RuleFinding {
    let line = call.line.max(1) as usize;
    RuleFinding { causes: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message: format!(
            "{file}:{line}: executed SQL is not statically recoverable, so an OFFSET in a dynamic SELECT cannot be ruled out; pass a SQL literal or trusted tagged template, or set unanalyzableSql: ignore"
        ),
        import: None,
        target: Some("unanalyzable".to_string()), uncovered_lines: Vec::new()
    }
}

pub(super) fn finding(file: &str, offset: &SqlOffsetFact, ordinal: usize) -> RuleFinding {
    let line = offset.line.max(1);
    let text = match offset.kind {
        OffsetUse::Zero => "OFFSET 0 used as an optimizer fence; use a MATERIALIZED CTE (WITH x AS MATERIALIZED (...))",
        OffsetUse::Other => "do not use SQL OFFSET; use cursor pagination, LIMIT + 1, COUNT, EXISTS, or ROW_NUMBER() instead",
    };
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: file.to_string(),
        line,
        message: format!("{file}:{line}: {text}"),
        import: None,
        target: Some(if ordinal == 1 {
            "offset".to_string()
        } else {
            format!("offset#{ordinal}")
        }),
    }
}
