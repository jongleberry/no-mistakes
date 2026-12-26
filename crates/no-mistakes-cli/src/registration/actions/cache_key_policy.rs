use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::rules::host::{
    suppress_rule_findings_with_sources, NoMistakesActionsHost,
};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rules_actions::cache_key_policy::RULE_ID;
use no_mistakes_rules_actions::rules::cache_key_policy as moved;
use std::path::{Path, PathBuf};

/// Prepared evaluation that audits `allowedHashFilesPatterns` entries for staleness.
pub(super) fn diagnostics_prepared(
    host: &NoMistakesActionsHost<'_>,
    files: &[PathBuf],
    session: Option<&AnalysisSession>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let NoMistakesActionsHost {
        root,
        config,
        sources,
        ..
    } = *host;
    let mut output = AnalysisDiagnostics::default();
    for rule in config.rule_applications(RULE_ID) {
        let options: no_mistakes_rules_actions::cache_key_policy::options::Options =
            rule.try_rule_options()?;
        let selectors = options.allowed_hash_files_patterns;
        let audit = no_mistakes_core::codebase::rules::host::ExceptionAudit::new(
            root,
            config,
            rule,
            sources,
            "allowedHashFilesPatterns",
            &selectors,
        );
        let tracked = !selectors.is_empty() && audit.audit.reports_unused();
        let checked = |path: &Path| audit.checked(path);
        output.append(moved::diagnostics_for_application(
            host,
            rule,
            files,
            defer_suppression,
            tracked.then_some(&audit.audit.usage),
            Some(&checked),
        )?);
        output.findings.extend(audit.finish_application(
            root,
            config,
            rule,
            sources,
            session,
            |path| {
                let rel = no_mistakes_core::codebase::ts_source::relative_slash_path(root, path);
                no_mistakes_rules_actions::rules::workflow_files::gha_kind(&rel).is_some()
            },
        )?);
    }
    if !defer_suppression {
        suppress_rule_findings_with_sources(root, &mut output.findings, sources);
        suppress_rule_findings_with_sources(root, &mut output.advisories, sources);
    }
    Ok(no_mistakes_rule_kernel::file_diagnostics::sorted(output))
}
