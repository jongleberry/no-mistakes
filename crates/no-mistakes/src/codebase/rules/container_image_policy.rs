use super::github_actions_host::NoMistakesActionsHost;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::{file_diagnostics::AnalysisDiagnostics, finding::RuleFinding};
pub(crate) use no_mistakes_rules_actions::container_image_policy::validate_rule;
pub use no_mistakes_rules_actions::container_image_policy::RULE_ID;
use no_mistakes_rules_actions::container_image_policy::{
    compile_options, evaluate, evaluate_application, ContainerHost, DockerfileDocument, Options,
};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

impl ContainerHost for NoMistakesActionsHost<'_> {
    fn dockerfile_document(&self, path: &Path, source: Arc<str>) -> Arc<DockerfileDocument> {
        self.sources.dockerfile_document(path, source)
    }
}

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    super::check_sourced_standalone(&root, config, check_with_files)
}

super::diagnostic_source_rule_entrypoints!();

pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    evaluate(
        &NoMistakesActionsHost::new(root, config, sources),
        files,
        defer_suppression,
    )
}

/// Prepared evaluation that audits `allowedExpressions` entries for staleness.
pub fn diagnostics_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let host = NoMistakesActionsHost::new(root, config, sources);
    let mut output = AnalysisDiagnostics::default();
    for rule in config.rule_applications(RULE_ID) {
        let raw: Options = rule.strict_rule_options()?;
        let selectors = raw.allowed_expressions.clone();
        let compiled = compile_options(raw)?;
        let audit = super::allow_audit::ExceptionAudit::new(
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
            &host,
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
                let rel = crate::codebase::ts_source::relative_slash_path(root, path);
                compiled.scans_file(&rel, explicit)
            },
        )?);
    }
    if !defer_suppression {
        super::suppression::suppress_rule_findings_with_sources(root, &mut output.findings, sources);
        super::suppression::suppress_rule_findings_with_sources(root, &mut output.advisories, sources);
    }
    super::sort_findings(&mut output.findings);
    super::sort_findings(&mut output.advisories);
    Ok(output)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
