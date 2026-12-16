use crate::ast::TokenKind as Kind;
use crate::codebase::postgres::sql_identifier_syntax::FileFacts;
use crate::codebase::postgres::{EmbeddedSqlFileFacts, EmbeddedSqlOptions};
use oxc_ast::ast::Program;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
mod literals;

type Span = (u32, u32);

#[derive(Default)]
pub(crate) struct CallFingerprints {
    pub(super) calls: BTreeMap<Span, String>,
    pub(super) reasons: BTreeMap<Span, String>,
}

pub(crate) fn fingerprints(
    path: &Path,
    program: &Program<'_>,
    source: &str,
    embedded: &[(EmbeddedSqlOptions, EmbeddedSqlFileFacts)],
    low: Option<&FileFacts>,
) -> CallFingerprints {
    let spans = embedded
        .iter()
        .filter(|(_, file)| file.record_unproven_spans)
        .flat_map(|(_, file)| {
            file.call_spans
                .iter()
                .copied()
                .chain(file.ratchet_unproven.iter().flatten().map(|site| site.span))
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
                .chain(facts.literal_member_spans.iter().copied())
                .chain(facts.initializer_members.iter().map(|(span, _)| *span))
                .chain(facts.ratchet_members.iter().map(|(span, _, _)| *span))
        }))
        .collect::<BTreeSet<_>>();
    if spans.is_empty() {
        return CallFingerprints::default();
    }
    let init_spans: BTreeSet<Span> = low
        .iter()
        .flat_map(|facts| {
            facts
                .ratchet_call_inits
                .values()
                .flat_map(|inits| inits.iter().copied())
        })
        .collect();
    let literals = literals::collect(program, &spans, &init_spans);
    let lines = source_line_starts(source);
    let reasons = program
        .comments
        .iter()
        .filter(|comment| comment.is_line())
        .filter_map(|comment| {
            let content = comment.content_span();
            let reason = reason(source.get(content.start as usize..content.end as usize)?)?;
            let line = lines.partition_point(|offset| *offset <= comment.span.end as usize);
            let start = lines[line - 1];
            let leading = source[start..comment.span.start as usize].trim().is_empty();
            let call = if leading {
                let target_start = *lines.get(line)?;
                let target_end = lines.get(line + 1).copied().unwrap_or(source.len());
                spans
                    .range((target_start as u32, 0)..)
                    .next()
                    .copied()
                    .filter(|span| (span.0 as usize) < target_end)?
            } else {
                spans
                    .range((start as u32, 0)..(comment.span.start, 0))
                    .copied()
                    .max_by_key(|s| {
                        let at = if s.1 <= comment.span.start { s.1 } else { s.0 };
                        (at, std::cmp::Reverse(s.0))
                    })?
            };
            Some((call, reason.to_owned()))
        })
        .collect();
    let calls = crate::ast::with_cached_tokens(path, program, |tokens| {
        let canonical_span = |span: Span| -> Vec<String> {
            let first = tokens.partition_point(|token| token.span().end <= span.0);
            let end = first + tokens[first..].partition_point(|token| token.span().start < span.1);
            let selected = &tokens[first..end];
            selected
                .iter()
                .enumerate()
                .filter_map(|(index, token)| {
                    let range = token.span();
                    if token.kind() == Kind::Comma
                        && selected
                            .get(index + 1)
                            .is_some_and(|next| match next.kind() {
                                Kind::RParen | Kind::RCurly => true,
                                Kind::RBrack => {
                                    index > 0
                                        && !matches!(
                                            selected[index - 1].kind(),
                                            Kind::LBrack | Kind::Comma
                                        )
                                }
                                _ => false,
                            })
                    {
                        return None;
                    }
                    let text = source.get(range.start as usize..range.end as usize)?;
                    Some(canonical_js_token(
                        token.kind(),
                        text,
                        range.start,
                        &literals,
                    ))
                })
                .collect()
        };
        spans
            .into_iter()
            .map(|span| {
                let mut parts = canonical_span(span);
                if let Some(inits) = low.and_then(|facts| facts.ratchet_call_inits.get(&span)) {
                    let mut init_parts: Vec<Vec<String>> =
                        inits.iter().map(|&init| canonical_span(init)).collect();
                    init_parts.sort();
                    for init in init_parts {
                        parts.push("=init=".to_string());
                        parts.extend(init);
                    }
                }
                (span, crate::check_ratchet::fingerprint(parts))
            })
            .collect()
    })
    .unwrap_or_default();
    CallFingerprints { calls, reasons }
}

fn canonical_js_token(
    kind: Kind,
    text: &str,
    start: u32,
    literals: &literals::LiteralValues<'_>,
) -> String {
    let inner = match kind {
        Kind::Str | Kind::NoSubstitutionTemplate => text.get(1..text.len().saturating_sub(1)),
        Kind::TemplateHead | Kind::TemplateMiddle => text.get(1..text.len().saturating_sub(2)),
        Kind::TemplateTail => text.get(1..text.len().saturating_sub(1)),
        _ => None,
    };
    let inner = inner.map(|inner| literals.text.get(&start).copied().unwrap_or(inner));
    if let Some(sql) = literals.sql_parts.get(&start) {
        if matches!(kind, Kind::Str | Kind::NoSubstitutionTemplate) {
            return format!("sql:{sql}");
        }
        return format!("{kind:?}:{sql}");
    }
    inner.map_or_else(|| text.to_owned(), |inner| format!("{kind:?}:{inner}"))
}

pub(crate) fn sql_fingerprint(sql: &str) -> String {
    crate::check_ratchet::fingerprint(
        no_mistakes_postgres_sql::parse::fingerprint_text::from_source(sql, false),
    )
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
