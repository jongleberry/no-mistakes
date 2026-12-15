//! Proof status for one configured SQL policy obligation at an executor site.
use super::{EmbeddedSqlCall, EmbeddedSqlKind};
mod record;
pub use record::{record_sql_policy_verdicts, SqlBranchJudgment, SqlPolicyVerdictContext};

pub use crate::codebase::postgres_analysis::verdict::{
    SqlEvidenceKind, SqlObligationVerdict, SqlRuleApplication, SqlVerdictStatus,
};

pub(crate) fn sql_evidence_for_call(
    call: &EmbeddedSqlCall,
    status: SqlVerdictStatus,
) -> Option<SqlEvidenceKind> {
    if status == SqlVerdictStatus::Abstain {
        None
    } else if call.variants_truncated() {
        Some(SqlEvidenceKind::VerifiedPrefix)
    } else if !call.variants.is_empty() {
        Some(SqlEvidenceKind::ExhaustiveUnion)
    } else if call.kind == EmbeddedSqlKind::Dynamic {
        Some(SqlEvidenceKind::VerifiedPrefix)
    } else {
        Some(SqlEvidenceKind::Exact)
    }
}

pub use no_mistakes_postgres_engine::verdict::combine_sql_verdicts;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
