use super::CheckFactMap;
use crate::codebase::postgres::SqlVerdictStatus;
use std::collections::{BTreeMap, BTreeSet};

impl CheckFactMap {
    /// Count executor recovery failures before adding independent advisories.
    #[doc(hidden)]
    pub fn sql_skipped_statements(&self) -> BTreeMap<String, usize> {
        let mut counts = BTreeMap::new();
        let Some(sink) = &self.sql_verdicts else {
            return counts;
        };
        let verdicts = sink.lock().unwrap();
        let sites: BTreeSet<_> = verdicts
            .iter()
            .filter(|verdict| {
                verdict.status == SqlVerdictStatus::Abstain
                    && match verdict.rule.as_str() {
                        "postgres-no-offset" => true,
                        "postgres-explicit-columns" | "postgres-sql-shape-policy" => {
                            verdict.residual_reasons.iter().any(|reason| {
                                matches!(
                                    reason.as_str(),
                                    "unresolved-sql-fragment"
                                        | "missing-prepared-sql-facts"
                                        | "invalid-sql"
                                        | "sql-variants-truncated"
                                        | "opaque-sql-tail"
                                )
                            })
                        }
                        _ => false,
                    }
            })
            .map(|verdict| (verdict.rule.as_str(), verdict.file.as_str(), verdict.span))
            .collect();
        for (rule, _, _) in sites {
            *counts.entry(rule.to_owned()).or_insert(0) += 1;
        }
        counts
    }
}
