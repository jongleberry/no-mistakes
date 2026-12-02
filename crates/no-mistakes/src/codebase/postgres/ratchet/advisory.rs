use super::fingerprint;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres::SqlObligationVerdict;
use crate::codebase::postgres_analysis::SqlAdvisoryKey;
use crate::codebase::rules::RuleFinding;
use std::{collections::BTreeSet, path::Path};

impl CheckFactMap {
    pub(crate) fn baseline_native_statement(
        &self,
        path: &Path,
        (line, column): (usize, usize),
    ) -> Option<String> {
        let native = self.postgres().ratchet_native_files.get(path)?;
        let point = (line as u64, column as u64).into();
        let index = native
            .statements
            .partition_point(|(span, _)| span.end <= point);
        let (span, digest) = native.statements.get(index)?;
        (span.start <= point && point < span.end).then(|| digest.clone())
    }

    pub(crate) fn record_baseline_offset(&self, finding: &RuleFinding, sql: &str) {
        if let (Some(sink), Some(target)) = (&self.baseline_sql_gaps, &finding.target) {
            sink.offsets
                .entry((finding.file.clone(), finding.line, target.clone()))
                .or_default()
                .insert(fingerprint::sql_fingerprint(sql));
        }
    }

    pub(crate) fn record_baseline_advisory(&self, verdict: &SqlObligationVerdict, digest: String) {
        if let Some(sink) = &self.baseline_sql_gaps {
            sink.advisories
                .entry(advisory_key(verdict))
                .or_default()
                .insert(digest);
        }
    }
}

fn advisory_key(verdict: &SqlObligationVerdict) -> SqlAdvisoryKey {
    (
        verdict.profile.clone(),
        verdict.rule.clone(),
        verdict.file.clone(),
        verdict.span,
        verdict.subcheck.clone(),
    )
}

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
    verdict: &SqlObligationVerdict,
) -> Option<String> {
    if let Some(digest) = facts.baseline_sql_gaps.as_ref().and_then(|sink| {
        let digests = sink.advisories.get(&advisory_key(verdict))?;
        Some(if digests.len() == 1 {
            digests.first()?.clone()
        } else {
            crate::check_ratchet::fingerprint(digests.iter())
        })
    }) {
        return Some(digest);
    }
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
    call_digest(
        &path,
        facts,
        verdict.span,
        call,
        verdict.known_prefix.as_deref(),
    )
}

pub(crate) fn call_digest(
    path: &Path,
    facts: &CheckFactMap,
    span: super::Span,
    call: Option<(super::Span, &crate::codebase::postgres::EmbeddedSqlCall)>,
    prefix: Option<&str>,
) -> Option<String> {
    let span = call.map_or(span, |(span, _)| span);
    let call_digest = facts
        .ts
        .get(path)
        .and_then(|file| file.postgres().ratchet_calls.calls.get(&span));
    let sql: BTreeSet<_> = call
        .into_iter()
        .flat_map(|(_, call)| {
            call.sql_text
                .iter()
                .chain(call.variants.iter().map(|variant| &variant.sql_text))
        })
        .map(String::as_str)
        .chain(prefix)
        .map(fingerprint::sql_fingerprint)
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

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "advisory_tests.rs"]
mod tests;
