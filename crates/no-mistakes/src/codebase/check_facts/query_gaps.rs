use super::CheckFactMap;
use crate::codebase::postgres::SqlResidualReason;
use crate::codebase::rules::RuleFinding;

/// A rule can collapse identical diagnostics on one line. Keep the call spans
/// before that happens, separately from the public per-rule rows.
pub(crate) struct QueryGap {
    pub finding: RuleFinding,
    pub span: (u32, u32),
    pub reason: SqlResidualReason,
    pub application: String,
    pub context: String,
}

impl CheckFactMap {
    #[doc(hidden)]
    pub fn record_query_gap(
        &self,
        finding: &RuleFinding,
        span: (u32, u32),
        reason: SqlResidualReason,
        application: String,
        context: String,
    ) {
        if span.0 >= span.1 {
            return;
        }
        self.query_gaps.lock().unwrap().push(QueryGap {
            finding: finding.clone(),
            span,
            reason,
            application,
            context,
        });
    }

    pub(crate) fn take_query_gaps(&self) -> Vec<QueryGap> {
        std::mem::take(&mut *self.query_gaps.lock().unwrap())
    }
}
