//! Low-effort SQL identifier findings and obligation verdicts.
use super::finding;
use no_mistakes_postgres_engine::{EmbeddedSqlOptions, SqlObligationVerdict, SqlVerdictStatus};
use no_mistakes_rule_kernel::{config::analysis_policy::Unanalyzable, finding::RuleFinding};
use std::path::Path;
const REWRITE: &str = "pass a literal SQL string or template directly to the imported executor, or through one local const; keep relation names literal and pass external data as bind values";

pub struct LowProof<'a> {
    pub sources: &'a [String],
    pub unknown: bool,
    pub rule_id: &'a str,
    pub policy: Unanalyzable,
}

impl LowProof<'_> {
    pub fn append_findings(
        &self,
        findings: &mut Vec<RuleFinding>,
        root: &Path,
        path: &Path,
        line: u32,
        diagnostic_message: fn(&str) -> String,
    ) {
        let Self {
            sources,
            unknown,
            rule_id,
            policy,
        } = *self;
        for source in sources {
            findings.push(finding(
                root,
                rule_id,
                path,
                line,
                diagnostic_message(source),
                Some(source.clone()),
                Some(source.clone()),
            ));
        }
        if unknown && policy == Unanalyzable::Report {
            findings.push(finding(
                root,
                rule_id,
                path,
                line,
                format!("SQL identifier provenance is unanalyzable at effort low; {REWRITE}"),
                None,
                None,
            ));
        }
    }
    pub fn verdict(
        &self,
        profile: &EmbeddedSqlOptions,
        rel: &str,
        span: (u32, u32),
    ) -> SqlObligationVerdict {
        let Self {
            sources,
            unknown,
            rule_id,
            policy,
        } = *self;
        SqlObligationVerdict {
            profile: profile.clone(),
            rule: rule_id.into(),
            application: None,
            subcheck: "identifier-provenance".into(),
            file: rel.to_owned(),
            span,
            status: if !sources.is_empty() {
                SqlVerdictStatus::Violation
            } else if unknown {
                SqlVerdictStatus::Abstain
            } else {
                SqlVerdictStatus::ProvenClear
            },
            advisory: unknown && policy == Unanalyzable::Advise,
            evidence: None,
            known_prefix: None,
            helper_lines: Vec::new(),
            residual_reasons: if unknown {
                vec![format!(
                    "SQL identifier provenance is unanalyzable at effort low; {REWRITE}"
                )]
            } else {
                Vec::new()
            },
        }
    }
}
