use super::fingerprint;
use crate::codebase::check_facts::CheckFactMap;
use std::{collections::BTreeSet, path::Path};

pub(crate) fn line_digest(
    path: &Path,
    facts: &CheckFactMap,
    line: usize,
    span: Option<super::super::Span>,
) -> Option<String> {
    let postgres = facts.postgres();
    let mut parts = BTreeSet::new();
    if let Some(native) = postgres.ratchet_native_files.get(path) {
        let target = line as u64;
        let start = native
            .statements
            .partition_point(|(range, _)| range.end.line < target);
        parts.extend(
            native.statements[start..]
                .iter()
                .take_while(|(range, _)| range.start.line <= target)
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

pub(super) fn statement_at_cursor<'a>(
    statements: &'a [(sqlparser::tokenizer::Span, String)],
    point: sqlparser::tokenizer::Location,
    cursor: &mut usize,
    mut visits: Option<&mut usize>,
) -> Option<&'a (sqlparser::tokenizer::Span, String)> {
    if statements
        .get(*cursor)
        .is_none_or(|(span, _)| point < span.start)
    {
        *cursor = statements.partition_point(|(span, _)| {
            if let Some(count) = visits.as_deref_mut() {
                *count += 1;
            }
            span.end <= point
        });
    } else {
        while let Some((span, _)) = statements.get(*cursor) {
            if let Some(count) = visits.as_deref_mut() {
                *count += 1;
            }
            if span.end <= point {
                *cursor += 1;
            } else {
                break;
            }
        }
    }
    let statement = statements.get(*cursor)?;
    (statement.0.start <= point && point < statement.0.end).then_some(statement)
}

impl CheckFactMap {
    pub(super) fn native_statement_at(
        &self,
        path: &Path,
        (line, column): (usize, usize),
    ) -> Option<&(sqlparser::tokenizer::Span, String)> {
        let native = self.postgres().ratchet_native_files.get(path)?;
        let point = (line as u64, column as u64).into();
        let index = native
            .statements
            .partition_point(|(span, _)| span.end <= point);
        let statement = native.statements.get(index)?;
        (statement.0.start <= point && point < statement.0.end).then_some(statement)
    }

    #[doc(hidden)]
    pub fn record_baseline_native_offset(
        &self,
        finding: &crate::codebase::rules::RuleFinding,
        path: &Path,
        (line, column): (usize, usize),
        cursor: &mut usize,
    ) {
        let Some(native) = self.postgres().ratchet_native_files.get(path) else {
            return;
        };
        let point = (line as u64, column as u64).into();
        if let Some((_, digest)) = statement_at_cursor(&native.statements, point, cursor, None) {
            self.record_baseline_offset_digest(finding, digest.clone());
        }
    }
}

pub(super) fn overlaps(left: super::super::Span, right: super::super::Span) -> bool {
    left.0 < right.1 && left.1 > right.0
}

#[cfg(test)]
mod tests;
