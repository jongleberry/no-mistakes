use super::super::{fragment_uncertainty, sql_finding, CompiledOptions, StarPolicy, RULE_ID};
use super::{StatementEvaluation, StatementSiteFinding};
use no_mistakes_postgres_engine::{
    EmbeddedSqlFileFacts, SchemaCatalog, SqlObligationVerdict, SqlStatementFileFacts,
    SqlVerdictStatus,
};
use no_mistakes_postgres_sql::statements::{SqlFactSite, SqlStarProjectionFact};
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
) -> Vec<RuleFinding> {
    if !opts.fail_unanalyzable {
        return Vec::new();
    }
    let mut findings = Vec::new();
    for file in embedded {
        let rel = relative_slash_path(root, &file.path);
        for call in &file.calls {
            if call.is_unanalyzable() {
                findings.push(sql_finding(
                    &rel,
                    call.line.max(1) as usize,
                    unanalyzable_message,
                    "unanalyzable",
                ));
            }
        }
    }
    findings
}

#[expect(
    clippy::too_many_arguments,
    reason = "internal helper borrowing already-resolved statement evaluation context"
)]
pub(super) fn record_width_uncertainty(
    opts: &CompiledOptions,
    catalog: &SchemaCatalog,
    is_native: bool,
    site: &SqlFactSite,
    star: &SqlStarProjectionFact,
    returning: bool,
    file: &str,
    source: &Option<Arc<str>>,
    evaluation: &mut StatementEvaluation,
) -> bool {
    if opts
        .policy
        .allows_whole_row(star.within_function.as_deref())
    {
        return false;
    }
    let kind = if returning { "RETURNING *" } else { "SELECT *" };
    let Some(detail) = fragment_uncertainty(catalog, &star.relation, opts.policy.max_columns, kind)
    else {
        return false;
    };
    if !detail.starts_with("unknown-relation-width:") {
        return false;
    }
    let line = star.line.max(1);
    if is_native && opts.advise_unanalyzable {
        let subcheck = if returning {
            "returning-star"
        } else {
            "select-star"
        };
        evaluation.advisories.push(native_advisory(
            &opts.policy,
            file,
            LineSpans::new(source.as_deref().unwrap_or_default()).span(line),
            subcheck,
            &detail,
        ));
    }
    if !opts.fail_unanalyzable {
        return false;
    }
    evaluation.findings.push(StatementSiteFinding {
        site: site.clone(),
        source: source.clone(),
        finding: sql_finding(file, line, &detail, "unanalyzable"),
        baseline_position: None,
    });
    true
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
