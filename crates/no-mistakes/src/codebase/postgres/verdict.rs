//! Proof status for one configured SQL policy obligation at an executor site.

mod record;
pub use record::{
    record_sql_policy_verdicts, SqlBranchJudgment, SqlPolicyVerdictContext, SqlResidualReason,
};

pub use crate::codebase::postgres_analysis::verdict::{
    SqlEvidenceKind, SqlObligationVerdict, SqlRuleApplication, SqlVerdictStatus,
};

pub use no_mistakes_postgres_engine::verdict::combine_sql_verdicts;
pub(crate) use no_mistakes_postgres_engine::verdict::sql_evidence_for_call;
