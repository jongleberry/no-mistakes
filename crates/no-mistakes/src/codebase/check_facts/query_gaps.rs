mod application;

pub use application::QueryApplication;

use super::CheckFactMap;
use crate::codebase::postgres::{SqlObligationVerdict, SqlResidualReason};
use crate::codebase::rules::{FindingCause, RuleFinding};
use std::collections::BTreeMap;

#[derive(Default)]
pub(crate) struct QueryEvidence {
    gaps: Vec<QueryGap>,
    // Some verdicts retain prose for consumers. Keep their typed reason alongside it.
    prose: BTreeMap<VerdictKey, SqlResidualReason>,
    low: BTreeMap<VerdictKey, Option<SqlResidualReason>>,
}
type VerdictKey = (String, (u32, u32), String, usize, String);
fn verdict_key(row: &SqlObligationVerdict, index: usize) -> VerdictKey {
    let f = row.file.clone();
    let r = row.rule.clone();
    let s = row.subcheck.clone();
    (f, row.span, r, index, s)
}
/// Accept only one kind of query uncertainty, with no other unresolved obligation.
pub(crate) fn query_reason<'a>(
    reasons: impl Iterator<Item = &'a String>,
) -> Option<SqlResidualReason> {
    use SqlResidualReason::{
        InvalidSql, OpaqueSqlTail, SqlVariantsTruncated, UnresolvedSqlFragment,
    };
    let mut reason = None;
    for raw in reasons {
        let next = match SqlResidualReason::parse_code(raw)? {
            OpaqueSqlTail | UnresolvedSqlFragment => OpaqueSqlTail,
            InvalidSql => InvalidSql,
            SqlVariantsTruncated => SqlVariantsTruncated,
            _ => return None,
        };
        if reason.replace(next).is_some_and(|old| old != next) {
            return None;
        }
    }
    reason
}

/// A rule can collapse identical diagnostics on one line. Keep the call spans
/// before that happens, separately from the public per-rule rows.
pub(crate) struct QueryGap {
    pub rule: String,
    pub file: String,
    pub line: usize,
    pub target: Option<String>,
    pub span: (u32, u32),
    pub reason: SqlResidualReason,
    pub application: QueryApplication,
    pub context: [String; 3],
}
impl CheckFactMap {
    #[doc(hidden)]
    pub fn record_query_gap(
        &self,
        finding: &mut RuleFinding,
        span: (u32, u32),
        reason: SqlResidualReason,
        application: &QueryApplication,
        context: String,
    ) {
        self.record_query_context(
            finding,
            span,
            reason,
            application,
            [context, String::new(), String::new()],
        );
    }

    /// Group the blocker independently from the SQL prefix and test input.
    /// Some rules report a subset while others share the call site.
    pub(crate) fn record_query_context(
        &self,
        finding: &mut RuleFinding,
        span: (u32, u32),
        reason: SqlResidualReason,
        application: &QueryApplication,
        context: [String; 3],
    ) {
        if span.0 >= span.1 {
            return;
        }
        // Mark only the originating finding. A violation or an unrelated abstention
        // may share even its target on the same line. Keep spans out of per-rule
        // deduplication and baseline identities.
        finding.causes.push(FindingCause {
            kind: reason.code(),
            file: finding.file.clone(),
            line: Some(finding.line),
            callee: None,
            detail: reason.explanation().into(),
        });
        self.query_gaps.lock().unwrap().gaps.push(QueryGap {
            file: finding.file.clone(),
            line: finding.line,
            rule: finding.rule.clone(),
            target: finding.target.clone(),
            span,
            reason,
            application: application.clone(),
            context,
        });
    }

    #[doc(hidden)]
    pub fn record_prose_gap(
        &self,
        row: &SqlObligationVerdict,
        index: usize,
        reason: SqlResidualReason,
    ) {
        self.query_gaps
            .lock()
            .unwrap()
            .prose
            .insert(verdict_key(row, index), reason);
    }
    // Capture codes before low-effort guidance is added to the public verdict.
    pub(super) fn record_low_gap(&self, row: &SqlObligationVerdict, index: usize) {
        if row.advisory && !row.residual_reasons.is_empty() {
            let reason = query_reason(row.residual_reasons.iter());
            self.query_gaps
                .lock()
                .unwrap()
                .low
                .entry(verdict_key(row, index))
                .and_modify(|prev| {
                    if *prev != reason {
                        *prev = None;
                    }
                })
                .or_insert(reason);
        }
    }
    pub(crate) fn verdict_gap(&self, row: &SqlObligationVerdict) -> Option<SqlResidualReason> {
        let index = row.application.as_ref().map_or(0, |app| app.index);
        query_reason(row.residual_reasons.iter()).or_else(|| {
            let evidence = self.query_gaps.lock().unwrap();
            let key = verdict_key(row, index);
            evidence
                .prose
                .get(&key)
                .copied()
                .or_else(|| evidence.low.get(&key).copied().flatten())
        })
    }
    pub(crate) fn take_query_gaps(&self) -> Vec<QueryGap> {
        std::mem::take(&mut self.query_gaps.lock().unwrap().gaps)
    }
}
