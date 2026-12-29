mod line;
pub(crate) use line::line_digest;
use line::overlaps;

use super::fingerprint;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres::SqlObligationVerdict;
use crate::codebase::postgres_analysis::{SqlAdvisoryKey, SqlAdvisoryOwner};
use crate::codebase::rules::RuleFinding;
use std::{collections::BTreeSet, path::Path};

impl CheckFactMap {
    #[doc(hidden)]
    pub fn baseline_native_statement(
        &self,
        path: &Path,
        position: (usize, usize),
    ) -> Option<String> {
        self.native_statement_at(path, position)
            .map(|(_, digest)| digest.clone())
    }

    pub fn record_baseline_offset(&self, finding: &RuleFinding, sql: &str) {
        self.record_baseline_offset_digest(finding, fingerprint::sql_fingerprint(sql));
    }

    pub(super) fn record_baseline_offset_digest(&self, finding: &RuleFinding, digest: String) {
        if let (Some(sink), Some(target)) = (&self.baseline_sql_gaps, &finding.target) {
            sink.offsets
                .entry((finding.file.clone(), finding.line, target.clone()))
                .or_default()
                .insert(digest);
        }
    }

    pub fn record_baseline_advisory_owner(
        &self,
        verdict: &SqlObligationVerdict,
        owner: SqlAdvisoryOwner,
        digest: String,
        legacy_digest: Option<String>,
    ) {
        if let Some(sink) = &self.baseline_sql_gaps {
            sink.advisory_owners
                .entry(advisory_key(verdict))
                .or_default()
                .insert((owner, digest, legacy_digest));
        }
    }

    #[doc(hidden)]
    pub fn baseline_advisory_owners(
        &self,
        verdict: &SqlObligationVerdict,
    ) -> Vec<(SqlAdvisoryOwner, String, Option<String>)> {
        self.baseline_sql_gaps
            .as_ref()
            .and_then(|sink| {
                let owners = sink.advisory_owners.get(&advisory_key(verdict))?;
                Some(owners.iter().cloned().collect())
            })
            .unwrap_or_default()
    }

    #[doc(hidden)]
    pub fn record_baseline_native_finding(
        &self,
        finding: &RuleFinding,
        path: &Path,
        position: (usize, usize),
    ) {
        let Some(sink) = &self.baseline_sql_gaps else {
            return;
        };
        let Some((_, digest)) = self.native_statement_at(path, position) else {
            return;
        };
        let raw = digest.clone();
        let current = match finding.target.as_deref() {
            Some(target) if !target.is_empty() => {
                crate::check_ratchet::fingerprint([raw.as_str(), target])
            }
            _ => raw.clone(),
        };
        sink.native_findings
            .entry((
                finding.rule.clone(),
                finding.file.clone(),
                finding.line,
                finding.message.clone(),
            ))
            .or_default()
            .entry((position.0 as u64, position.1 as u64))
            .or_insert((current, raw));
    }
}

fn advisory_key(verdict: &SqlObligationVerdict) -> SqlAdvisoryKey {
    (
        verdict.profile.clone(),
        verdict.rule.clone(),
        verdict.file.clone(),
        verdict.span,
        verdict.subcheck.clone(),
        verdict.status as u8,
        verdict.residual_reasons.clone(),
    )
}

pub(crate) fn advisory_digest(
    root: &Path,
    facts: &CheckFactMap,
    verdict: &SqlObligationVerdict,
) -> Option<String> {
    let path = facts.resolve_verdict_path(root, verdict);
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

#[doc(hidden)]
pub fn call_digest(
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
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "advisory/tests.rs"]
mod verdict_paths_tests;
