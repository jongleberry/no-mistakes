use super::options::EmbeddedSqlOptions;
use serde::Serialize;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SqlVerdictStatus {
    Violation,
    ProvenClear,
    Abstain,
}

pub const FRAGMENT_REWRITE: &str = "Replace the wildcard with the required columns or put the projection and its source in one literal SQL fragment.";

pub mod reason;
pub use reason::SqlResidualReason;

/// A branch judgment made by the owning rule's actual policy evaluator.
pub struct SqlBranchJudgment {
    pub status: SqlVerdictStatus,
    pub survives_unknown: bool,
    pub reason: Option<SqlResidualReason>,
}

impl SqlBranchJudgment {
    pub fn clear() -> Self {
        Self {
            status: SqlVerdictStatus::ProvenClear,
            survives_unknown: false,
            reason: None,
        }
    }

    pub fn violation(survives_unknown: bool) -> Self {
        Self {
            status: SqlVerdictStatus::Violation,
            survives_unknown,
            reason: None,
        }
    }

    pub fn abstain(reason: SqlResidualReason) -> Self {
        Self {
            status: SqlVerdictStatus::Abstain,
            survives_unknown: false,
            reason: Some(reason),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SqlEvidenceKind {
    Exact,
    ExhaustiveUnion,
    VerifiedPrefix,
    PolicyExemption,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SqlRuleApplication {
    pub index: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SqlObligationVerdict {
    pub profile: EmbeddedSqlOptions,
    pub rule: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub application: Option<SqlRuleApplication>,
    pub subcheck: String,
    pub file: String,
    pub span: (u32, u32),
    pub status: SqlVerdictStatus,
    pub advisory: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evidence: Option<SqlEvidenceKind>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub known_prefix: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub helper_lines: Vec<u32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub residual_reasons: Vec<String>,
}

/// Combine every permitted branch of one obligation. The caller must supply
/// `exhaustive = false` for `Possible`, a cap overflow, or an unproved branch.
/// A positive finding survives an open branch only when its evaluator proved
/// the violation independently of the missing SQL.
pub fn combine_sql_verdicts(
    branches: &[SqlVerdictStatus],
    exhaustive: bool,
    positive_survives_unknown: bool,
) -> SqlVerdictStatus {
    let violation = branches.contains(&SqlVerdictStatus::Violation);
    if violation && (exhaustive || positive_survives_unknown) {
        return SqlVerdictStatus::Violation;
    }
    if exhaustive
        && !branches.is_empty()
        && branches
            .iter()
            .all(|branch| *branch == SqlVerdictStatus::ProvenClear)
    {
        return SqlVerdictStatus::ProvenClear;
    }
    SqlVerdictStatus::Abstain
}

use crate::{EmbeddedSqlCall, EmbeddedSqlKind};
pub mod record;
pub fn sql_evidence_for_call(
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

#[cfg(test)]
mod tests;
