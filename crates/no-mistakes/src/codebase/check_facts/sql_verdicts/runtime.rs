use super::{CheckFactMap, SqlApplicationFacts, SqlObligationVerdict};
use crate::codebase::postgres::{EmbeddedSqlFileFacts, EmbeddedSqlOptions, SqlStatementFileFacts};
use crate::codebase::postgres_analysis::hooks;
use std::path::Path;

/// Borrow request-owned facts with runtime SQL selection local to an application.
#[doc(hidden)]
pub trait SqlFactContext: Sync {
    fn application_index(&self) -> Option<usize> {
        self.prepared()
            .sql_application
            .as_ref()
            .map(|app| app.index)
    }
    fn prepared(&self) -> &CheckFactMap;
    fn record_sql_verdict(&self, verdict: SqlObligationVerdict);
    #[doc(hidden)]
    fn unrecoverable_sql_message(&self, problem: &str) -> String {
        if self.is_low_sql() {
            return self.sql_unanalyzable_message(problem);
        }
        no_mistakes_postgres_engine::rule_options::unrecoverable_sql(problem)
    }
    #[doc(hidden)]
    fn is_low_sql(&self) -> bool {
        self.low_sql_application().is_some()
    }
    #[doc(hidden)]
    fn low_sql_application(&self) -> Option<(&str, usize)> {
        None
    }
    #[doc(hidden)]
    fn embedded_sql(
        &self,
        path: &Path,
        profile: &EmbeddedSqlOptions,
    ) -> anyhow::Result<&EmbeddedSqlFileFacts> {
        if let Some((rule, index)) = self.low_sql_application() {
            return (hooks().low_sql_embedded)(self.prepared(), path, profile, rule, index);
        }
        (hooks().embedded_sql)(self.prepared(), path, profile)
    }
    #[doc(hidden)]
    fn postgres_statements(
        &self,
        path: &Path,
        profile: Option<&EmbeddedSqlOptions>,
    ) -> anyhow::Result<&[SqlStatementFileFacts]> {
        if let (Some(profile), Some((rule, index))) = (profile, self.low_sql_application()) {
            return (hooks().low_sql_statements)(self.prepared(), path, profile, rule, index);
        }
        (hooks().postgres_statements)(self.prepared(), path, profile)
    }
    #[doc(hidden)]
    fn record_sql_advisory(&self, advisory: SqlObligationVerdict) {
        self.prepared().record_sql_advisory(advisory);
    }
    #[doc(hidden)]
    fn record_accepted_statement_bound(
        &self,
        rule: &str,
        file: &str,
        line: usize,
        rows: u64,
        justification: &str,
    ) {
        self.prepared().record_accepted_statement_bound(
            crate::codebase::check_facts::AcceptedStatementBound {
                rule: rule.to_string(),
                file: file.to_string(),
                line,
                rows,
                justification: justification.to_string(),
            },
        );
    }
    /// Explain the low tier's static rewrite while preserving maximum-effort messages.
    fn sql_unanalyzable_message(&self, message: &str) -> String {
        if self.is_low_sql() {
            format!("{message}; {LOW_SQL_REWRITE}")
        } else {
            message.to_string()
        }
    }
    fn wants_sql_verdicts(&self) -> bool {
        self.prepared().wants_sql_verdicts()
    }
}

impl SqlApplicationFacts<'_> {
    /// Select the bounded prepared SQL projection without copying request facts.
    pub fn with_low_sql(mut self, rule: &str) -> Self {
        self.low_rule = Some(rule.to_string());
        self
    }

    // Capture the typed reason before adding the public rewrite guidance.
    pub(super) fn explain_low(&self, verdict: &mut SqlObligationVerdict) {
        if self.low_rule.is_some() && !verdict.residual_reasons.is_empty() {
            self.facts.record_low_gap(verdict, self.index);
            verdict.residual_reasons.push(LOW_SQL_REWRITE.to_string());
            verdict.residual_reasons.sort();
            verdict.residual_reasons.dedup();
        }
    }
}

pub(crate) const LOW_SQL_REWRITE: &str = "SQL is unanalyzable at effort low; pass valid SQL as a literal string or interpolation-free template directly to the configured executor or through one local const; remove JavaScript escapes or use effort max for inferred SQL";
