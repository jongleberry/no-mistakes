mod measure_files;
mod reconcile;

use no_mistakes_core::codebase::rules::rule_set::{CoveragePatchEvalOutcome, CoveragePatchRule};
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rules_testing::coverage_patch::{self, lcov_files, PatchCoverage, RULE_ID};

pub(super) const RULE: CoveragePatchRule = CoveragePatchRule {
    require_records: |root, configured, sources| {
        let resolved =
            lcov_files::resolve_lcov_files(root, &root.canonicalize()?, &configured.lcov_files)?;
        no_mistakes_rule_kernel::lcov_providers::resolve(
            RULE_ID,
            &configured.lcov_providers,
            resolved.iter().map(|(name, _)| name.as_str()),
        )?;
        measure_files::require_records(&resolved, sources)
    },
    evaluate: |request| {
        let mut coverage = PatchCoverage::with_strip_prefixes(
            &no_mistakes_invocation::RepoPath::slash_os_display(request.root),
            &request.options.strip_prefixes,
        );
        let canonical_root = request.root.canonicalize()?;
        let resolved_lcovs = lcov_files::resolve_lcov_files(
            request.root,
            &canonical_root,
            &request.options.lcov_files,
        )?;
        let reports = no_mistakes_core::codebase::rules::lcov_reports::PatchReports::new(
            no_mistakes_core::codebase::rules::lcov_reports::PatchReportsRequest {
                root: request.root,
                facts: request.facts,
                sources: request.sources,
                rule: RULE_ID,
                providers: &request.options.lcov_providers,
                mode: request.options.lcov_provider_mode,
                head: request.options.head.as_deref(),
                changed_added: request.changed_added,
            },
            resolved_lcovs.iter().map(|(name, _)| name.as_str()),
        )?;
        if request.options.require_records {
            measure_files::require_records(&resolved_lcovs, request.sources)?;
        }
        let mut output = no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics::default();
        let coverage_incomplete = measure_files::load_lcovs(
            request.policy,
            &mut coverage,
            &resolved_lcovs,
            &reports,
            request.sources,
            &mut output,
        )?;
        let unverified = reports.into_unverified();
        let mut measured = measure_files::measure_changed(
            request.root,
            request.policy,
            &coverage,
            request.baseline,
            request.changed_added,
            request.sources,
            &mut output,
        );
        for (file, (line, reason)) in unverified {
            output.unanalyzable(
                request.policy,
                coverage_patch::unavailable(
                    &file,
                    line as usize,
                    &format!(
                        "cannot verify Bun LCOV source: {reason}; keeping LCOV counts as reported"
                    ),
                ),
            );
            measured.unproven_files.insert(file);
        }
        for finding in output.findings.iter_mut().chain(&mut output.advisories) {
            finding.message = with_message(request.message, std::mem::take(&mut finding.message));
        }
        let (evaluated, allowance_used) = coverage_patch::evaluate(
            request.options,
            &measured.counts,
            request.entry,
            request.message,
        );
        let used_allowance_files = measured
            .counts
            .iter()
            .zip(&allowance_used)
            .filter(|&(_, used)| *used)
            .map(|(counts, _)| counts.file().to_owned())
            .collect();
        output.findings.extend(evaluated);
        Ok(CoveragePatchEvalOutcome {
            findings: output.findings,
            advisories: output.advisories,
            coverage_incomplete,
            unproven_files: measured.unproven_files,
            used_allowance_files,
        })
    },
};
