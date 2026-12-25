use super::classify::{annotation_status, judge_sql, TextProof};
use no_mistakes_postgres_engine::{
    verdict::combine_sql_verdicts, EmbeddedSqlCall, EmbeddedSqlKind, SqlEvidenceKind,
    SqlResidualReason, SqlVerdictStatus,
};

pub type AnnotationVerdict = (
    SqlVerdictStatus,
    Option<SqlEvidenceKind>,
    Vec<String>,
    Option<String>,
);

/// Read prepared proofs only when the retained variants do not settle the call.
pub fn evaluate<'a>(
    call: &EmbeddedSqlCall,
    valid: impl Fn(usize) -> bool,
    trusted_append: impl FnOnce() -> bool,
    prefix: impl FnOnce() -> Option<&'a Option<String>>,
    proven_prefix: impl FnOnce() -> Option<&'a Option<String>>,
) -> AnnotationVerdict {
    if !call.variants.is_empty() {
        let branches = call
            .variants
            .iter()
            .enumerate()
            .filter(|(variant_index, _)| valid(*variant_index))
            .map(|(_, version)| annotation_status(&version.sql_text))
            .collect::<Vec<_>>();
        if branches.is_empty() && !call.variants_truncated() {
            (
                SqlVerdictStatus::Abstain,
                None,
                vec![SqlResidualReason::InvalidComposedSql.code().to_string()],
                None,
            )
        } else if call.variants_truncated() {
            let truncated = vec![SqlResidualReason::SqlVariantsTruncated.code().to_string()];
            if branches.contains(&SqlVerdictStatus::Violation) {
                (
                    SqlVerdictStatus::Violation,
                    Some(SqlEvidenceKind::VerifiedPrefix),
                    truncated,
                    composed_prefix(call),
                )
            } else {
                match prefix() {
                    Some(Some(prefix)) => (
                        annotation_status(prefix),
                        Some(SqlEvidenceKind::VerifiedPrefix),
                        truncated,
                        Some(prefix.clone()),
                    ),
                    Some(None) | None => (
                        SqlVerdictStatus::Abstain,
                        None,
                        vec![
                            SqlResidualReason::SqlVariantsTruncated.code().to_string(),
                            SqlResidualReason::UnresolvedLeadingSql.code().to_string(),
                        ],
                        composed_prefix(call),
                    ),
                }
            }
        } else {
            let exhaustive = branches.len() == call.variants.len();
            (
                combine_sql_verdicts(&branches, exhaustive, true),
                exhaustive.then_some(SqlEvidenceKind::ExhaustiveUnion),
                Vec::new(),
                composed_prefix(call),
            )
        }
    } else if trusted_append() {
        (
            SqlVerdictStatus::ProvenClear,
            Some(SqlEvidenceKind::VerifiedPrefix),
            Vec::new(),
            call.sql_text.clone(),
        )
    } else {
        let projected = if call.kind == EmbeddedSqlKind::Composed {
            prefix()
        } else if call.kind == EmbeddedSqlKind::Dynamic {
            proven_prefix().filter(|prefix| {
                prefix
                    .as_deref()
                    .is_some_and(|sql| annotation_status(sql) == SqlVerdictStatus::ProvenClear)
            })
        } else {
            None
        };
        let (sql, used_projection) = match projected {
            Some(Some(sql)) => (Some(sql.as_str()), true),
            Some(None) => (None, true),
            None => (call.sql_text.as_deref(), false),
        };
        let proof = if used_projection {
            TextProof::Prepared
        } else if call.kind == EmbeddedSqlKind::Dynamic {
            TextProof::Partial
        } else {
            TextProof::Exact
        };
        let (status, evidence, residual) = judge_sql(sql, proof);
        (
            status,
            evidence,
            residual,
            sql.map(str::to_string).filter(|_| {
                used_projection || call.is_unanalyzable() || call.kind == EmbeddedSqlKind::Composed
            }),
        )
    }
}

fn composed_prefix(call: &EmbeddedSqlCall) -> Option<String> {
    (call.is_unanalyzable() || call.kind == EmbeddedSqlKind::Composed)
        .then(|| call.sql_text.clone())
        .flatten()
}
