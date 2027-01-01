//! An unknown call is not proof of a forbidden one, so `unanalyzable` decides it.
use anyhow::Result;
use no_mistakes_core::config::v2::schema::RuleDef;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub(super) fn route(
    config: &NoMistakesConfig,
    application: &RuleDef,
    findings: Vec<RuleFinding>,
    output: &mut AnalysisDiagnostics,
) -> Result<()> {
    let policy = config.effective_rule_analysis(application)?.unanalyzable;
    for finding in findings {
        let unknown = finding
            .target
            .as_deref()
            .is_some_and(|target| target.starts_with("unknown "));
        if unknown {
            output.unanalyzable(policy, finding);
        } else {
            output.findings.push(finding);
        }
    }
    Ok(())
}
