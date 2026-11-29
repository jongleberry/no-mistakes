use super::options::EmbeddedSqlOptions;
use serde::Serialize;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SqlVerdictStatus {
    Violation,
    ProvenClear,
    Abstain,
}

/// A branch judgment made by the owning rule's actual policy evaluator.
pub struct SqlBranchJudgment {
    pub status: SqlVerdictStatus,
    pub survives_unknown: bool,
    pub reason: Option<&'static str>,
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

    pub fn abstain(reason: &'static str) -> Self {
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
