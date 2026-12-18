use super::github_actions_host::NoMistakesActionsHost;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use no_mistakes_rules_actions::cache_key_policy::RULE_ID;
use no_mistakes_rules_actions::rules::cache_key_policy as moved;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    super::check_sourced_standalone(&root, config, check_with_files)
}

super::diagnostic_source_rule_entrypoints!();

#[doc(hidden)]
pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let host = NoMistakesActionsHost::new(root, config, sources);
    moved::diagnostics_with_files_and_sources(&host, files, defer_suppression)
}

/// Prepared evaluation that audits `allowedHashFilesPatterns` entries for staleness.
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
        let options: no_mistakes_rules_actions::cache_key_policy::options::Options =
            rule.try_rule_options()?;
        let selectors = options.allowed_hash_files_patterns.clone();
        let audit = super::allow_audit::ExceptionAudit::new(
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
            &host,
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
                let rel = crate::codebase::ts_source::relative_slash_path(root, path);
                no_mistakes_rules_actions::rules::workflow_files::gha_kind(&rel).is_some()
            },
        )?);
    }
    if !defer_suppression {
        super::suppression::suppress_rule_findings_with_sources(root, &mut output.findings, sources);
        super::suppression::suppress_rule_findings_with_sources(root, &mut output.advisories, sources);
    }
    Ok(no_mistakes_rule_kernel::file_diagnostics::sorted(output))
}

pub(super) fn collect_application_errors(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &RuleDef,
) -> Result<BTreeSet<String>> {
    let sources = super::source_store_for_files(&[]);
    let host = NoMistakesActionsHost::new(root, config, &sources);
    moved::collect_application_errors(&host, rule)
}
