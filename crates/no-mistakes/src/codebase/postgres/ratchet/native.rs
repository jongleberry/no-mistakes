use super::fingerprint::reason;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::check_outcome::CheckFailure;
use crate::codebase::postgres_analysis::RatchetSqlSite;
use crate::codebase::ts_source::relative_slash_path;
use no_mistakes_postgres_sql::parse::fingerprint_text;
use sqlparser::tokenizer::{Span, Token, TokenWithSpan, Whitespace};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Clone, Default)]
pub(crate) struct RatchetNativeFile {
    pub(crate) statements: Vec<(Span, String)>,
    reasons: BTreeMap<usize, String>,
    pub(crate) ddl_only: bool,
}

pub(crate) fn input_failures(facts: &CheckFactMap) -> Vec<CheckFailure> {
    let postgres = facts.postgres();
    let failed: BTreeMap<_, _> = postgres
        .schema
        .iter()
        .filter_map(|(path, entry)| entry.as_ref().err().map(|error| (path, error)))
        .chain(
            postgres
                .statements
                .iter()
                .filter_map(|(path, entry)| entry.as_ref().err().map(|error| (path, error))),
        )
        .collect();
    failed
        .into_iter()
        .filter(|(path, _)| postgres.ratchet_native_files.contains_key(*path))
        .map(|(path, error)| CheckFailure {
            consumer: "check.baselineRatchet".to_string(),
            file: Some(path.clone()),
            property: None,
            message: error.message.to_string(),
        })
        .collect()
}

pub(crate) fn ddl_only_scope(
    plan: &crate::codebase::check_facts::CheckFactPlan,
    root: &Path,
    path: &Path,
) -> Option<bool> {
    if plan.postgres_native_ratchet_scopes.is_empty() {
        return Some(false);
    }
    let relative = relative_slash_path(root, path);
    let mut matching = plan
        .postgres_native_ratchet_scopes
        .iter()
        .filter(|scope| scope.includes(path, &relative))
        .peekable();
    matching.peek()?;
    Some(matching.all(|scope| {
        crate::codebase::rules::postgres_unanalyzable_schema::uses_ddl_projection(&scope.rule_id)
    }))
}

pub(crate) fn prepare(
    source: &str,
    tokens: &[TokenWithSpan],
    has_failures: bool,
) -> RatchetNativeFile {
    let retained;
    let tokens = if (tokens.is_empty() && has_failures)
        || tokens
            .iter()
            .any(|token| matches!(token.token, Token::UnicodeStringLiteral(_)))
    {
        retained = fingerprint_text::lex_native_with_prefix(source);
        if retained.is_empty() {
            tokens
        } else {
            retained.as_slice()
        }
    } else {
        tokens
    };
    RatchetNativeFile {
        ddl_only: false,
        statements: fingerprint_text::statements(tokens)
            .map(|(lines, parts)| (lines, crate::check_ratchet::fingerprint(parts)))
            .collect(),
        reasons: if has_failures {
            reasons(source, tokens)
        } else {
            BTreeMap::new()
        },
    }
}

pub(super) fn collect(root: &Path, facts: &CheckFactMap) -> Vec<RatchetSqlSite> {
    let postgres = facts.postgres();
    let mut files = BTreeMap::<_, BTreeMap<_, _>>::new();
    for (path, file) in &postgres.schema {
        let Some(prepared) = postgres.ratchet_native_files.get(path) else {
            continue;
        };
        if let Ok(file) = file {
            let gaps = files.entry(path).or_default();
            let ddl = &file.ddl_facts().unanalyzable_statements;
            if prepared.ddl_only || std::ptr::eq(ddl, &file.unanalyzable_statements) {
                for gap in ddl {
                    gaps.insert((gap.line, gap.column, gap.ratchet_text.as_str()), true);
                }
            } else {
                for gap in &file.unanalyzable_statements {
                    gaps.insert((gap.line, gap.column, gap.ratchet_text.as_str()), false);
                }
                for gap in ddl {
                    if let Some(visible) =
                        gaps.get_mut(&(gap.line, gap.column, gap.ratchet_text.as_str()))
                    {
                        *visible = true;
                    }
                }
            }
        }
    }
    for (path, rows) in &postgres.statements {
        if !postgres
            .ratchet_native_files
            .get(path)
            .is_some_and(|file| !file.ddl_only)
        {
            continue;
        }
        if let Ok(rows) = rows {
            let gaps = files.entry(path).or_default();
            for gap in rows.iter().flat_map(|row| &row.parse_failures) {
                gaps.entry((gap.line, gap.column, gap.ratchet_text.as_str()))
                    .or_insert_with(|| {
                        !postgres.schema.contains_key(path) && gap.schema_unanalyzable
                    });
            }
        }
    }
    files
        .into_iter()
        .filter(|(_, rows)| !rows.is_empty())
        .flat_map(|(path, rows)| {
            let file = relative_slash_path(root, path);
            let prepared = postgres.ratchet_native_files.get(path);
            rows.into_iter()
                .map(move |((line, _, key), ddl_visible)| RatchetSqlSite {
                    file: file.clone(),
                    analysis_profiles: if ddl_visible {
                        BTreeSet::new()
                    } else {
                        BTreeSet::from([crate::check_ratchet::NATIVE_FULL_PROFILE.to_owned()])
                    },
                    line,
                    fingerprint: crate::check_ratchet::fingerprint([key]),
                    unproven: false,
                    exemption: prepared.and_then(|file| file.reasons.get(&line)).cloned(),
                })
        })
        .collect()
}

fn reasons(source: &str, tokens: &[TokenWithSpan]) -> BTreeMap<usize, String> {
    let lines = source.lines().collect::<Vec<_>>();
    tokens
        .iter()
        .filter_map(|token| {
            let Token::Whitespace(Whitespace::SingleLineComment { comment, prefix }) = &token.token
            else {
                return None;
            };
            if prefix != "--" {
                return None;
            }
            let line = token.span.start.line as usize;
            let column = token.span.start.column as usize;
            let leading = lines
                .get(line.checked_sub(1)?)?
                .chars()
                .take(column.saturating_sub(1))
                .all(char::is_whitespace);
            Some((line + usize::from(leading), reason(comment)?.to_owned()))
        })
        .collect()
}

#[cfg(test)]
#[path = "native_tests.rs"]
mod tests;
