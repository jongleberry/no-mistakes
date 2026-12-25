use super::{CompiledOptions, RULE_ID};
use no_mistakes_postgres_engine::{SqlObligationVerdict, SqlResidualReason, SqlVerdictStatus};
use no_mistakes_rule_kernel::finding::RuleFinding;

const REWRITE: &str = "pass valid SQL as a literal string or interpolation-free template directly to the imported executor or through one local const; remove JavaScript escapes or use effort max for inferred SQL";

#[derive(Default)]
pub struct Outcome {
    pub unknown: bool,
    pub invalid: bool,
    pub violation: bool,
}

impl Outcome {
    pub fn verdict(
        &self,
        opts: &CompiledOptions,
        rel: &str,
        span: (u32, u32),
    ) -> SqlObligationVerdict {
        let Self {
            unknown: is_unknown,
            invalid,
            violation: has_violation,
        } = *self;
        SqlObligationVerdict {
            profile: opts.embedded.clone(),
            rule: RULE_ID.into(),
            application: None,
            subcheck: "offset".into(),
            file: rel.to_owned(),
            span,
            status: if has_violation {
                SqlVerdictStatus::Violation
            } else if is_unknown {
                SqlVerdictStatus::Abstain
            } else {
                SqlVerdictStatus::ProvenClear
            },
            advisory: is_unknown && opts.advise_unanalyzable,
            evidence: None,
            known_prefix: None,
            helper_lines: Vec::new(),
            residual_reasons: if invalid {
                vec![SqlResidualReason::InvalidSql.code().into()]
            } else if is_unknown {
                vec![format!("SQL is unanalyzable at effort low; {REWRITE}")]
            } else {
                Vec::new()
            },
        }
    }
}

pub fn unknown(file: &str, line: u32) -> RuleFinding {
    RuleFinding { causes: Vec::new(),
        rule: RULE_ID.into(),
        file: file.into(),
        line: line as usize,
        message: format!(
            "{file}:{}: SQL is unanalyzable at effort low, so an OFFSET cannot be ruled out; {REWRITE}",
            line
        ),
        import: None,
        target: Some("unanalyzable".into()), uncovered_lines: Vec::new()
    }
}
