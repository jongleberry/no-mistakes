use super::{CheckResults, SuppressedFinding};
use anyhow::Result;
use no_mistakes::check_ratchet::{advisories, BaselineCoverage, BaselineRun, BaselineSite};
use no_mistakes::codebase::check_facts::CheckFactMap;
use no_mistakes::codebase::check_outcome::CheckFailure;
use no_mistakes::codebase::ts_source::SourceStore;
use no_mistakes::config::v2::NoMistakesConfig;
use std::path::Path;

pub(super) fn sites(
    root: &Path,
    sources: &SourceStore,
    facts: &CheckFactMap,
    config: &NoMistakesConfig,
    findings: &[super::RuleFinding],
    suppressed: &[SuppressedFinding],
    advisory_sql: &mut advisories::SqlFingerprints,
) -> (Vec<BaselineSite>, Vec<CheckFailure>) {
    let (mut sites, failures) = advisories::sites_with_failures(
        root,
        sources,
        facts,
        config,
        findings,
        suppressed,
        advisory_sql,
    );
    sites.extend(
        (no_mistakes::codebase::postgres_analysis::hooks().ratchet_sites)(root, sources, facts)
            .into_iter()
            .map(|site| BaselineSite {
                complexity_symbol: None,
                diagnostic_file: None,
                analysis_profiles: site.analysis_profiles,
                kind: if site.unproven {
                    "unproven-query"
                } else {
                    "unanalyzable"
                }
                .into(),
                file: site.file,
                line: Some(site.line),
                fingerprint: site.fingerprint,
                legacy_fingerprints: site.legacy_fingerprints,
                exemption: site.exemption,
                message: site.uncertain.then(|| "Could not establish the final SQL of this member query. Existing unmatched allowances for this file were retained.".to_owned()),
            }),
    );
    (sites, failures)
}

pub(super) fn append_advisory_failures(
    warnings: &mut Vec<String>,
    incomplete: &mut Vec<CheckFailure>,
    advisory_failures: Vec<CheckFailure>,
) {
    for failure in &advisory_failures {
        let file = failure
            .file
            .as_ref()
            .map(|file| {
                format!(
                    " `{}`",
                    no_mistakes::invocation::RepoPath::slash_os_display(file)
                )
            })
            .unwrap_or_default();
        warnings.push(format!("{}{file}: {}", failure.consumer, failure.message));
    }
    incomplete.extend(advisory_failures);
}

impl CheckResults {
    pub fn finish_baseline(
        &mut self,
        baseline: Option<BaselineRun>,
        mut coverage: BaselineCoverage,
    ) -> Result<()> {
        if let Some(baseline) = baseline {
            if self.has_blocking_incomplete() || self.warnings.len() != self.analysis_warning_count
            {
                coverage = BaselineCoverage::Incomplete;
            }
            coverage.set_incomplete_unused_directive_paths(std::mem::take(
                &mut self.incomplete_unused_directive_paths,
            ));
            for site in &self.baseline_sites {
                if site.kind == "unproven-query" {
                    if let Some(message) = &site.message {
                        coverage.retain_member_allowances(&site.file);
                        self.warnings.push(format!(
                            "{}:{}: {message}",
                            site.file,
                            site.line.unwrap_or_default()
                        ));
                        self.analysis_warning_count += 1;
                    }
                }
            }
            self.baseline_ratchet =
                Some(baseline.finish(std::mem::take(&mut self.baseline_sites), coverage)?);
        }
        Ok(())
    }
}
