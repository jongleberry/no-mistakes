use crate::CheckFactMapPostgresExt as _;
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::check_outcome::CheckFailure;
use no_mistakes_core::codebase::postgres_analysis::RatchetSqlSite;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use no_mistakes_postgres_sql::parse::fingerprint_text;
use sqlparser::tokenizer::{Span, Token, TokenWithSpan};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
#[path = "native/copied_columns.rs"]
mod copied_columns;
#[derive(Clone, Default)]
#[doc(hidden)]
pub struct RatchetNativeFile {
    pub(crate) statements: Vec<(Span, String)>,
    pub(crate) statement_gap_keys: Vec<(Span, String)>,
    reasons: Vec<copied_columns::ReasonDirective>,
    pub(crate) ddl_only: bool,
    pub(crate) check_copied_columns: bool,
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
pub(crate) fn ratchet_scope(
    plan: &no_mistakes_core::codebase::check_facts::CheckFactPlan,
    root: &Path,
    path: &Path,
) -> Option<(bool, bool)> {
    let relative = relative_slash_path(root, path);
    let mut matching = plan
        .postgres_native_ratchet_scopes
        .iter()
        .filter(|scope| scope.includes(path, &relative))
        .peekable();
    matching.peek()?;
    let (mut ddl_only, mut check_copied_columns) = (true, false);
    for scope in matching {
        ddl_only &=
            no_mistakes_core::codebase::rules::postgres_unanalyzable_schema::uses_ddl_projection(
                &scope.rule_id,
            );
        check_copied_columns |= scope.rule_id == "postgres-generated-column-predicates";
    }
    Some((ddl_only, check_copied_columns))
}

#[doc(hidden)]
pub fn prepare(source: &str, tokens: &[TokenWithSpan], has_failures: bool) -> RatchetNativeFile {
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
    let raw_statements: Vec<_> = fingerprint_text::statements(tokens).collect();
    RatchetNativeFile {
        ddl_only: false,
        check_copied_columns: false,
        statements: raw_statements
            .iter()
            .map(|(lines, parts)| (*lines, no_mistakes_core::check_ratchet::fingerprint(parts)))
            .collect(),
        statement_gap_keys: raw_statements
            .into_iter()
            .map(|(lines, parts)| (lines, parts.join("\0")))
            .collect(),
        reasons: if has_failures || source.contains("no-mistakes-unanalyzable") {
            copied_columns::reasons(source, tokens)
        } else {
            Vec::new()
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
            if !prepared.ddl_only && prepared.check_copied_columns {
                copied_columns::collect_gaps(file, prepared, gaps);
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
            let reasons = prepared
                .map(|file| {
                    copied_columns::resolve_reasons(
                        file,
                        rows.keys().map(|&(line, column, _)| (line, column)),
                    )
                })
                .unwrap_or_default();
            rows.into_iter()
                .map(move |((line, column, key), ddl_visible)| {
                    let start = prepared.map_or((line, column), |file| {
                        copied_columns::statement_start(file, (line, column))
                    });
                    RatchetSqlSite {
                        file: file.clone(),
                        analysis_profiles: if ddl_visible {
                            BTreeSet::new()
                        } else {
                            BTreeSet::from([
                                no_mistakes_core::check_ratchet::NATIVE_FULL_PROFILE.to_owned()
                            ])
                        },
                        line,
                        fingerprint: no_mistakes_core::check_ratchet::fingerprint([key]),
                        legacy_fingerprints: Vec::new(),
                        unproven: false,
                        uncertain: false,
                        exemption: reasons.get(&start).cloned(),
                    }
                })
        })
        .collect()
}

#[cfg(test)]
#[path = "native_tests.rs"]
mod tests;
