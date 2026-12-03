use super::fingerprint;
use crate::codebase::check_facts::CheckFactMap;
use std::{collections::BTreeSet, path::Path};

pub(crate) fn line_digest(
    path: &Path,
    facts: &CheckFactMap,
    line: usize,
    span: Option<super::super::Span>,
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

pub(super) fn overlaps(left: super::super::Span, right: super::super::Span) -> bool {
    left.0 < right.1 && left.1 > right.0
}

#[cfg(test)]
mod tests;
