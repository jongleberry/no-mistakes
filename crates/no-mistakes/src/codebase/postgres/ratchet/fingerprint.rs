use crate::codebase::postgres::sql_identifier_syntax::FileFacts;
use crate::codebase::postgres::{EmbeddedSqlFileFacts, EmbeddedSqlOptions};
use oxc_ast::ast::Program;
use oxc_parser::Kind;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

type Span = (u32, u32);

#[derive(Default)]
pub(crate) struct CallFingerprints {
    pub(super) calls: BTreeMap<Span, String>,
    pub(super) reasons: BTreeMap<usize, String>,
}

pub(crate) fn fingerprints(
    path: &Path,
    program: &Program<'_>,
    source: &str,
    embedded: &[(EmbeddedSqlOptions, EmbeddedSqlFileFacts)],
    low: &Option<FileFacts>,
) -> CallFingerprints {
    let spans = embedded
        .iter()
        .filter(|(_, file)| file.record_unproven_spans)
        .flat_map(|(_, file)| {
            file.call_spans
                .iter()
                .copied()
                .chain(file.unproven_member_queries.iter().map(|site| site.span))
                .chain(file.pending_relative.call_spans.values().copied())
                .chain(
                    file.pending_relative
                        .diagnostic_member_queries
                        .values()
                        .map(|site| site.span),
                )
        })
        .chain(low.iter().flat_map(|facts| {
            facts
                .profiles
                .iter()
                .flat_map(|(_, calls)| calls.iter().map(|call| call.span))
                .chain(
                    facts
                        .application_calls
                        .values()
                        .flat_map(|calls| calls.iter().map(|call| call.span)),
                )
        }))
        .collect::<BTreeSet<_>>();
    if spans.is_empty() {
        return CallFingerprints::default();
    }
    let lines = source_line_starts(source);
    let reasons = program
        .comments
        .iter()
        .filter(|comment| comment.is_line())
        .filter_map(|comment| {
            let span = comment.content_span();
            let reason = reason(source.get(span.start as usize..span.end as usize)?)?;
            let line = lines.partition_point(|offset| *offset <= comment.span.end as usize);
            let start = lines[line - 1];
            let leading = source[start..comment.span.start as usize].trim().is_empty();
            Some((line + usize::from(leading), reason.to_owned()))
        })
        .collect();
    let calls = crate::ast::with_cached_tokens(path, program, |tokens| {
        spans
            .into_iter()
            .map(|span| {
                let first = tokens.partition_point(|token| token.span().end <= span.0);
                let end =
                    first + tokens[first..].partition_point(|token| token.span().start < span.1);
                let last = end.saturating_sub(1);
                let trailing_comma = last.checked_sub(1).filter(|&index| {
                    tokens[last].kind() == Kind::RParen && tokens[index].kind() == Kind::Comma
                });
                let parts = (first..end)
                    .filter(|index| Some(*index) != trailing_comma)
                    .filter_map(|index| {
                        let token = tokens[index];
                        let range = token.span();
                        let text = source.get(range.start as usize..range.end as usize)?;
                        Some(canonical_js_token(token.kind(), text))
                    });
                (span, crate::check_ratchet::fingerprint(parts))
            })
            .collect()
    })
    .unwrap_or_default();
    CallFingerprints { calls, reasons }
}

fn canonical_js_token(kind: Kind, text: &str) -> String {
    let inner = match kind {
        Kind::Str | Kind::NoSubstitutionTemplate => text.get(1..text.len().saturating_sub(1)),
        Kind::TemplateHead | Kind::TemplateMiddle => text.get(1..text.len().saturating_sub(2)),
        Kind::TemplateTail => text.get(1..text.len().saturating_sub(1)),
        _ => None,
    };
    if let Some(inner) =
        inner.filter(|inner| kind != Kind::Str || inner.split_whitespace().count() > 1)
    {
        return format!("{kind:?}:{}", sql_fingerprint(inner));
    }
    inner.map_or_else(|| text.to_owned(), |inner| format!("{kind:?}:{inner}"))
}

pub(super) fn sql_fingerprint(sql: &str) -> String {
    use sqlparser::{
        dialect::PostgreSqlDialect,
        tokenizer::{Token, Tokenizer},
    };
    match Tokenizer::new(&PostgreSqlDialect {}, sql).tokenize() {
        Ok(tokens) => {
            crate::check_ratchet::fingerprint(tokens.into_iter().filter_map(|token| match token {
                Token::Whitespace(_) => None,
                Token::Word(word) if word.quote_style.is_none() => {
                    Some(word.value.to_ascii_lowercase())
                }
                token => Some(token.to_string()),
            }))
        }
        Err(_) => crate::check_ratchet::fingerprint([sql.trim()]),
    }
}

pub(super) fn reason(comment: &str) -> Option<&str> {
    let reason = comment
        .trim()
        .strip_prefix("no-mistakes-unanalyzable:")?
        .trim();
    (!reason.is_empty()).then_some(reason)
}

fn source_line_starts(source: &str) -> Vec<usize> {
    std::iter::once(0)
        .chain(memchr::memchr_iter(b'\n', source.as_bytes()).map(|offset| offset + 1))
        .collect()
}
