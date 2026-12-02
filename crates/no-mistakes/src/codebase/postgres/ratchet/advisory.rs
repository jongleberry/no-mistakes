use super::fingerprint;
use crate::codebase::check_facts::CheckFactMap;
use std::{collections::BTreeSet, path::Path};

pub(crate) fn line_digest(
    path: &Path,
    facts: &CheckFactMap,
    line: usize,
    span: Option<super::Span>,
    offset: Option<usize>,
) -> Option<String> {
    let postgres = facts.postgres();
    let mut parts = BTreeSet::new();
    if let Some(native) = postgres.ratchet_native_files.get(path) {
        let position: Option<sqlparser::tokenizer::Location> = offset.and_then(|offset| {
            let fact = postgres
                .statements
                .get(path)?
                .as_ref()
                .ok()?
                .iter()
                .flat_map(|statement| &statement.offset_uses)
                .nth(offset)?;
            (fact.line == line).then(|| (fact.line as u64, fact.column as u64).into())
        });
        parts.extend(
            native
                .statements
                .iter()
                .filter(|(range, _)| {
                    position.map_or_else(
                        || range.start.line <= line as u64 && (line as u64) <= range.end.line,
                        |point| range.start <= point && point < range.end,
                    )
                })
                .map(|(_, digest)| digest.clone()),
        );
    }
    if let Some(span) = span {
        if let Some(file) = facts.ts.get(path) {
            parts.extend(
                file.postgres()
                    .ratchet_calls
                    .calls
                    .iter()
                    .filter(|(call, _)| overlaps(**call, span))
                    .map(|(_, digest)| digest.clone()),
            );
        }
        for key in postgres
            .ratchet_non_ts
            .iter()
            .filter(|(file, _)| file == path)
        {
            let file = &postgres.non_ts_embedded[key];
            parts.extend(
                file.calls
                    .iter()
                    .filter(|call| overlaps(call.execution_range, span))
                    .filter_map(|call| call.sql_text.as_deref())
                    .map(fingerprint::sql_fingerprint),
            );
        }
    }
    (!parts.is_empty()).then(|| crate::check_ratchet::fingerprint(parts))
}

fn overlaps(left: super::Span, right: super::Span) -> bool {
    left.0 < right.1 && left.1 > right.0
}

pub(crate) fn advisory_digest(
    root: &Path,
    facts: &CheckFactMap,
    verdict: &crate::codebase::postgres::SqlObligationVerdict,
) -> Option<String> {
    let path = root.join(&verdict.file);
    let embedded = facts.embedded_sql(&path, &verdict.profile).ok();
    let call = embedded.and_then(|file| {
        let index = file
            .call_spans
            .iter()
            .position(|span| *span == verdict.span)
            .or_else(|| {
                file.call_spans
                    .iter()
                    .enumerate()
                    .filter(|(_, span)| overlaps(**span, verdict.span))
                    .min_by_key(|(_, span)| span.1.saturating_sub(span.0))
                    .map(|(index, _)| index)
            })?;
        Some((file.call_spans[index], &file.calls[index]))
    });
    let span = call.map_or(verdict.span, |(span, _)| span);
    let call_digest = facts
        .ts
        .get(&path)
        .and_then(|file| file.postgres().ratchet_calls.calls.get(&span));
    let sql: BTreeSet<_> = call
        .into_iter()
        .flat_map(|(_, call)| {
            call.sql_text
                .iter()
                .chain(call.variants.iter().map(|variant| &variant.sql_text))
        })
        .chain(verdict.known_prefix.iter())
        .map(|text| fingerprint::sql_fingerprint(text))
        .collect();
    if call_digest.is_none() && sql.is_empty() {
        return None;
    }
    Some(crate::check_ratchet::fingerprint(
        call_digest
            .iter()
            .map(|digest| digest.as_str())
            .chain(sql.iter().map(String::as_str)),
    ))
}
