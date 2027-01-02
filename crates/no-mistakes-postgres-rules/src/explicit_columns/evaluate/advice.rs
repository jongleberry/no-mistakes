use super::super::{sql_finding, CompiledOptions, StarPolicy, RULE_ID};
use no_mistakes_postgres_engine::{
    EmbeddedSqlFileFacts, SqlObligationVerdict, SqlStatementFileFacts, SqlVerdictStatus,
};
use no_mistakes_postgres_sql::statements::SqlFactSite;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::source_access::{read_language_source, RuleSources};
use std::path::Path;
use std::sync::Arc;

pub fn verdict_checks(opts: &CompiledOptions) -> Vec<String> {
    let mut checks = vec!["select-star".to_string()];
    if opts.policy.check_returning {
        checks.push("returning-star".to_string());
    }
    checks
}

pub fn evaluate_unanalyzable_calls(
    root: &Path,
    opts: &CompiledOptions,
    embedded: &[&EmbeddedSqlFileFacts],
    unanalyzable_message: &str,
    mut record: impl FnMut(&EmbeddedSqlFileFacts, usize, RuleFinding) -> RuleFinding,
) -> Vec<RuleFinding> {
    if !opts.fail_unanalyzable {
        return Vec::new();
    }
    let mut findings = Vec::new();
    for file in embedded {
        let rel = relative_slash_path(root, &file.path);
        for (index, call) in file.calls.iter().enumerate() {
            if call.is_unanalyzable() {
                findings.push(record(
                    file,
                    index,
                    sql_finding(
                        &rel,
                        call.line.max(1) as usize,
                        unanalyzable_message,
                        "unanalyzable",
                    ),
                ));
            }
        }
    }
    findings
}

pub(super) fn physical_source(
    root: &Path,
    sources: &impl RuleSources,
    facts: &SqlStatementFileFacts,
    site: &SqlFactSite,
    fallback_rel: &str,
    fallback_source: Option<&Arc<str>>,
) -> (String, Option<Arc<str>>) {
    let Some(path) = facts
        .variant_locations
        .as_ref()
        .and_then(|locations| locations.position(site.clone()))
        .and_then(|position| position.source_path.as_ref())
    else {
        return (fallback_rel.to_string(), fallback_source.cloned());
    };
    (
        relative_slash_path(root, path),
        read_language_source(sources, path),
    )
}

pub(super) struct LineSpans {
    starts: Vec<usize>,
    length: usize,
}

impl LineSpans {
    pub(super) fn new(source: &str) -> Self {
        Self {
            starts: std::iter::once(0)
                .chain(source.match_indices('\n').map(|(offset, _)| offset + 1))
                .collect(),
            length: source.len(),
        }
    }

    pub(super) fn span(&self, line: usize) -> (u32, u32) {
        let index = line.saturating_sub(1).min(self.starts.len() - 1);
        let start = self.starts[index];
        let end = self.starts.get(index + 1).copied().unwrap_or(self.length);
        (start as u32, end as u32)
    }
}

pub(super) fn native_advisory(
    opts: &StarPolicy,
    file: &str,
    span: (u32, u32),
    subcheck: &str,
    reason: &str,
) -> SqlObligationVerdict {
    SqlObligationVerdict {
        profile: opts.embedded.clone(),
        rule: RULE_ID.into(),
        application: None,
        subcheck: subcheck.into(),
        file: file.into(),
        span,
        status: SqlVerdictStatus::Abstain,
        advisory: true,
        evidence: None,
        known_prefix: None,
        helper_lines: Vec::new(),
        residual_reasons: vec![reason.into()],
    }
}
