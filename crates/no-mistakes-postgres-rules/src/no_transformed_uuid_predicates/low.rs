use no_mistakes_postgres_engine::SqlVerdictStatus;

pub struct Outcome {
    pub status: SqlVerdictStatus,
    pub uncertain: bool,
    pub reasons: Vec<String>,
}
impl Default for Outcome {
    fn default() -> Self {
        Self {
            status: SqlVerdictStatus::ProvenClear,
            uncertain: false,
            reasons: Vec::new(),
        }
    }
}

pub fn mark_reason(outcome: &mut Outcome, reason: impl Into<String>) {
    if outcome.status != SqlVerdictStatus::Violation {
        outcome.status = SqlVerdictStatus::Abstain;
    }
    outcome.uncertain = true;
    outcome.reasons.push(reason.into());
}

impl Outcome {
    pub fn mark_uncertain(&mut self, invalid: bool) {
        if self.status != SqlVerdictStatus::Violation {
            self.status = SqlVerdictStatus::Abstain;
        }
        self.reasons.push(if invalid {
            no_mistakes_postgres_engine::SqlResidualReason::InvalidSql
                .code()
                .into()
        } else {
            "SQL helper recovery has residual uncertainty".into()
        });
    }
    pub fn mark_input_unknown(&mut self) {
        mark_reason(self, "SQL is unanalyzable at effort low; pass a literal string or template directly to the imported executor, or through one local const; use effort max for inferred SQL");
    }
}
