use super::{CheckResults, SuppressedFinding};
use anyhow::Result;
use no_mistakes::check_ratchet::{advisories, BaselineCoverage, BaselineRun, BaselineSite};
use no_mistakes::codebase::check_facts::CheckFactMap;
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
) -> Vec<BaselineSite> {
    let mut sites = advisories::sites(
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
                legacy_fingerprints: Vec::new(),
                exemption: site.exemption,
                message: None,
            }),
    );
    sites
}

impl CheckResults {
    pub fn finish_baseline(
        &mut self,
        baseline: Option<BaselineRun>,
        mut coverage: BaselineCoverage,
    ) -> Result<()> {
        if let Some(baseline) = baseline {
            if !self.incomplete.is_empty() || self.warnings.len() != self.analysis_warning_count {
                coverage = BaselineCoverage::Incomplete;
            }
            coverage.set_incomplete_unused_directive_paths(std::mem::take(
                &mut self.incomplete_unused_directive_paths,
            ));
            self.baseline_ratchet =
                Some(baseline.finish(std::mem::take(&mut self.baseline_sites), coverage)?);
        }
        Ok(())
    }
}
