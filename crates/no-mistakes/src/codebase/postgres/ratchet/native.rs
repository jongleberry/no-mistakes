use super::fingerprint::reason;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres_analysis::RatchetSqlSite;
use crate::codebase::ts_source::relative_slash_path;
use sqlparser::tokenizer::{Token, TokenWithSpan, Whitespace};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

pub(super) fn collect(root: &Path, facts: &CheckFactMap) -> Vec<RatchetSqlSite> {
    let postgres = facts.postgres();
    let mut files = BTreeMap::<_, BTreeSet<_>>::new();
    for (path, file) in &postgres.schema {
        if let Ok(file) = file {
            files.entry(path).or_default().extend(
                file.unanalyzable_statements
                    .iter()
                    .map(|gap| (gap.line, gap.column, gap.ratchet_text.as_str())),
            );
        }
    }
    for (path, rows) in &postgres.statements {
        if let Ok(rows) = rows {
            files.entry(path).or_default().extend(
                rows.iter()
                    .flat_map(|row| &row.parse_failures)
                    .map(|gap| (gap.line, gap.column, gap.ratchet_text.as_str())),
            );
        }
    }
    files
        .into_iter()
        .filter(|(_, rows)| !rows.is_empty())
        .flat_map(|(path, rows)| {
            let file = relative_slash_path(root, path);
            let reasons = postgres.ratchet_native_reasons.get(path);
            rows.into_iter().map(move |(line, _, key)| RatchetSqlSite {
                file: file.clone(),
                line,
                fingerprint: crate::check_ratchet::fingerprint([key]),
                unproven: false,
                exemption: reasons.and_then(|reasons| reasons.get(&line)).cloned(),
            })
        })
        .collect()
}

pub(crate) fn reasons(source: &str, tokens: &[TokenWithSpan]) -> BTreeMap<usize, String> {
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
