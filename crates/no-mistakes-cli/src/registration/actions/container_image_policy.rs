use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::rules::host::{
    suppress_rule_findings_with_sources, NoMistakesActionsHost,
};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rules_actions::container_image_policy::{
    compile_options, evaluate_application, Options, RULE_ID,
};
use std::path::{Path, PathBuf};

/// Prepared evaluation that audits `allowedExpressions` entries for staleness.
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
        let raw: Options = rule.strict_rule_options()?;
        let selectors = raw.allowed_expressions.clone();
        let compiled = compile_options(raw)?;
        let audit = no_mistakes_core::codebase::rules::host::ExceptionAudit::new(
            root,
            config,
            rule,
            sources,
            "allowedExpressions",
            &selectors,
        );
        let tracked = !selectors.is_empty() && audit.audit.reports_unused();
        let checked = |path: &Path| audit.checked(path);
        output.append(evaluate_application(
            host,
            rule,
            files,
            tracked.then_some(&audit.audit.usage),
            Some(&checked),
        )?);
        let explicit = rule.options.get("dockerfileGlobs").is_some();
        output.findings.extend(audit.finish_application(
            root,
            config,
            rule,
            sources,
            session,
            |path| {
                let rel = no_mistakes_core::codebase::ts_source::relative_slash_path(root, path);
                compiled.scans_file(&rel, explicit)
            },
        )?);
    }
    if !defer_suppression {
        suppress_rule_findings_with_sources(root, &mut output.findings, sources);
        suppress_rule_findings_with_sources(root, &mut output.advisories, sources);
    }
    no_mistakes_rule_kernel::finding::sort_findings(&mut output.findings);
    no_mistakes_rule_kernel::finding::sort_findings(&mut output.advisories);
    Ok(output)
}
