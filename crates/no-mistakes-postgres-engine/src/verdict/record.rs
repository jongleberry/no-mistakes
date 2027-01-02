use super::{
    combine_sql_verdicts, SqlEvidenceKind, SqlObligationVerdict, SqlResidualReason,
    SqlVerdictStatus,
};

use super::SqlBranchJudgment;
use crate::{
    EmbeddedSqlCall, EmbeddedSqlFileFacts, EmbeddedSqlKind, EmbeddedSqlOptions,
    SqlStatementFileFacts,
};
use std::borrow::Cow;

enum Branch<'a> {
    MissingText,
    MissingFacts,
    Parsed(Box<Cow<'a, EmbeddedSqlCall>>, &'a SqlStatementFileFacts),
}

/// Prepared inputs shared by the owning rule's per-subcheck judgments.
pub struct SqlPolicyVerdictContext<'a, F> {
    pub record: F,
    pub embedded: &'a EmbeddedSqlFileFacts,
    pub statements: &'a [SqlStatementFileFacts],
}

/// Attach per-obligation proof to the same prepared call/statement projection
/// the rule already consumes. `checks` contains only enabled subchecks.
pub fn record_sql_policy_verdicts(
    context: SqlPolicyVerdictContext<'_, impl FnMut(SqlObligationVerdict)>,
    rule: &str,
    file: &str,
    profile: &EmbeddedSqlOptions,
    checks: &[String],
    advisory: bool,
    judge: impl Fn(&str, &EmbeddedSqlCall, &SqlStatementFileFacts) -> SqlBranchJudgment,
) {
    let SqlPolicyVerdictContext {
        mut record,
        embedded,
        statements,
    } = context;
    if checks.is_empty() {
        return;
    }
    let mut prepared = statements.iter();
    for (index, call) in embedded.calls.iter().enumerate() {
        let branches = call
            .statement_calls()
            .map(|version| match version.sql_text.as_ref() {
                None => Branch::MissingText,
                Some(_) => prepared.next().map_or(Branch::MissingFacts, |statement| {
                    Branch::Parsed(Box::new(version), statement)
                }),
            })
            .collect::<Vec<_>>();
        let exhaustive = !call.variants_truncated()
            && (call.kind != EmbeddedSqlKind::Dynamic || !call.variants.is_empty());
        for check in checks {
            let exhaustive = exhaustive
                || (check == "duplicate-keyed-lookups"
                    && call.variants_truncated()
                    && call
                        .variants
                        .iter()
                        .all(|variant| !variant.variants_truncated || variant.lookup_disjoint));
            let mut statuses = Vec::with_capacity(branches.len());
            let mut residual_reasons = Vec::new();
            let mut positive_survives_unknown = false;
            for branch in &branches {
                let judgment = match branch {
                    Branch::MissingText => {
                        SqlBranchJudgment::abstain(SqlResidualReason::UnresolvedSqlFragment)
                    }
                    Branch::MissingFacts => {
                        SqlBranchJudgment::abstain(SqlResidualReason::MissingPreparedSqlFacts)
                    }
                    Branch::Parsed(version, statement) => {
                        let result = judge(check, version.as_ref(), statement);
                        if statement.parse_failed {
                            residual_reasons.push(SqlResidualReason::InvalidSql.code().to_string());
                            if call.is_unanalyzable()
                                && result.status == SqlVerdictStatus::Violation
                                && result.survives_unknown
                            {
                                result
                            } else {
                                SqlBranchJudgment::abstain(SqlResidualReason::InvalidSql)
                            }
                        } else {
                            result
                        }
                    }
                };
                positive_survives_unknown |=
                    judgment.status == SqlVerdictStatus::Violation && judgment.survives_unknown;
                if let Some(reason) = judgment.reason {
                    residual_reasons.push(reason.code().to_string());
                }
                statuses.push(judgment.status);
            }
            if !exhaustive {
                residual_reasons.push(
                    if call.variants_truncated() {
                        SqlResidualReason::SqlVariantsTruncated
                    } else {
                        SqlResidualReason::OpaqueSqlTail
                    }
                    .code()
                    .to_string(),
                );
            }
            let status = combine_sql_verdicts(&statuses, exhaustive, positive_survives_unknown);
            residual_reasons.sort();
            residual_reasons.dedup();
            let evidence = match (status, call.variants.is_empty(), exhaustive) {
                (SqlVerdictStatus::Abstain, _, _) => None,
                (_, _, false) => Some(SqlEvidenceKind::VerifiedPrefix),
                (_, false, true) => Some(SqlEvidenceKind::ExhaustiveUnion),
                (_, true, true) => Some(SqlEvidenceKind::Exact),
            };
            record(SqlObligationVerdict {
                profile: profile.clone(),
                rule: rule.to_string(),
                application: None,
                subcheck: check.clone(),
                file: file.to_string(),
                span: embedded.call_spans[index],
                status,
                advisory,
                evidence,
                known_prefix: call
                    .is_unanalyzable()
                    .then(|| call.sql_text.clone())
                    .flatten(),
                helper_lines: embedded
                    .imported_call_lines
                    .get(&embedded.call_spans[index])
                    .cloned()
                    .unwrap_or_default(),
                residual_reasons,
            });
        }
    }
}

#[cfg(test)]
mod tests;
