use super::RuleFinding;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::path::Path;

pub(crate) use no_mistakes_rule_kernel::file_diagnostics::{sorted, InputUncertainty};

pub(crate) fn application(
    root: &Path,
    sources: &SourceStore,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    mut findings: Vec<RuleFinding>,
    defer_suppression: bool,
    uncertainty: InputUncertainty,
) -> Result<AnalysisDiagnostics> {
    if !defer_suppression {
        super::suppress_rule_findings_with_sources(root, &mut findings, sources);
        findings.retain(|finding| {
            if finding.target.as_deref() != Some("unanalyzable") {
                return true;
            }
            let path = crate::config::resolve(root, Path::new(&finding.file));
            if let Err(error) = sources.read_path(&path) {
                // SourceStore retains invalid bytes in its cached failure; no filesystem retry.
                let mut candidate = vec![finding.clone()];
                super::source_access::suppress_invalid_utf8(&mut candidate, &error);
                return !candidate.is_empty();
            }
            true
        });
    }
    route_application(config, rule, findings, |finding| match uncertainty {
        InputUncertainty::Read => sources
            .read_path(&crate::config::resolve(root, Path::new(&finding.file)))
            .is_err(),
        InputUncertainty::ReadOrParse => true,
    })
}

pub(crate) fn route_application(
    config: &NoMistakesConfig,
    rule: &RuleDef,
    findings: Vec<RuleFinding>,
    uncertain: impl Fn(&RuleFinding) -> bool,
) -> Result<AnalysisDiagnostics> {
    let policy = config.effective_rule_analysis(rule)?.unanalyzable;
    Ok(
        no_mistakes_rule_kernel::file_diagnostics::route_application(
            policy,
            rule.message.as_deref(),
            findings,
            uncertain,
        ),
    )
}

pub fn handles(rule: &str) -> bool {
    matches!(
        rule,
        super::RUST_MAX_LINES_PER_FILE
            | super::RUST_NO_INLINE_ALLOWS
            | super::RUST_NO_INLINE_TESTS
            | super::SWIFT_MAX_LINES_PER_FILE
            | super::SWIFT_NO_UNGUARDED_DARWIN_IMPORT
            | super::CSHARP_MAX_LINES_PER_FILE
            | super::CSHARP_NO_ASYNC_VOID_DELEGATE
            | super::NO_EMPTY_OR_COMMENTS_ONLY_FILES
            | super::NO_RAW_EPHEMERAL_PORT
            | super::PACKAGE_JSON_EXPORT_TARGET_PREFIX
            | super::STRUCTURED_CONFIG_POLICY
            | super::github_actions_pinned_hash::RULE_ID
    )
}

pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[std::path::PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    type Engine = fn(
        &Path,
        &NoMistakesConfig,
        &[std::path::PathBuf],
        &SourceStore,
        bool,
    ) -> Result<AnalysisDiagnostics>;
    let engines: &[(&[&str], Engine)] = &[
        (
            &[
                super::RUST_MAX_LINES_PER_FILE,
                super::RUST_NO_INLINE_ALLOWS,
                super::RUST_NO_INLINE_TESTS,
            ],
            super::rust_rules_combined::diagnostics_with_files_and_sources,
        ),
        (
            &[super::SWIFT_MAX_LINES_PER_FILE],
            super::swift_max_lines_per_file::diagnostics_with_files_and_sources,
        ),
        (
            &[super::SWIFT_NO_UNGUARDED_DARWIN_IMPORT],
            super::swift_no_unguarded_darwin_import::diagnostics_with_files_and_sources,
        ),
        (
            &[super::CSHARP_MAX_LINES_PER_FILE],
            super::csharp_max_lines_per_file::diagnostics_with_files_and_sources,
        ),
        (
            &[super::CSHARP_NO_ASYNC_VOID_DELEGATE],
            super::csharp_no_async_void_delegate::diagnostics_with_files_and_sources,
        ),
        (
            &[super::NO_EMPTY_OR_COMMENTS_ONLY_FILES],
            super::no_empty_or_comments_only_files::diagnostics_with_files_and_sources,
        ),
        (
            &[super::NO_RAW_EPHEMERAL_PORT],
            super::no_raw_ephemeral_port::diagnostics_with_files_and_sources,
        ),
        (
            &[super::PACKAGE_JSON_EXPORT_TARGET_PREFIX],
            super::package_json_export_target_prefix::diagnostics_with_files_and_sources,
        ),
        (
            &[super::STRUCTURED_CONFIG_POLICY],
            super::structured_config_policy::diagnostics_with_files_and_sources,
        ),
        (
            &[super::github_actions_pinned_hash::RULE_ID],
            super::github_actions_pinned_hash::diagnostics_with_files_and_sources,
        ),
    ];
    use rayon::prelude::*;
    let outputs: Result<Vec<_>> = engines
        .par_iter()
        .filter(|(rule_ids, _)| {
            rule_ids
                .iter()
                .any(|rule_id| super::rule_enabled(config, rule_id))
        })
        .map(|(_, engine)| engine(root, config, files, sources, defer_suppression))
        .collect();
    let mut diagnostics = AnalysisDiagnostics::default();
    for output in outputs? {
        diagnostics.append(output);
    }
    Ok(sorted(diagnostics))
}

pub(crate) fn collect_prepared_applications<App: Send>(
    rule_id: &str,
    root: &Path,
    apps: Vec<App>,
    sources: &SourceStore,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
    defer_suppression: bool,
    run: impl Fn(App) -> Result<AnalysisDiagnostics> + Sync,
) -> Result<AnalysisDiagnostics> {
    if apps.is_empty() {
        return Ok(AnalysisDiagnostics::default());
    }
    use rayon::prelude::*;
    let per_app: Result<Vec<Option<AnalysisDiagnostics>>> = apps
        .into_par_iter()
        .map(|app| {
            let outcome = run(app);
            match session {
                Some(session) => session.capture_check_result(rule_id, outcome),
                None => outcome.map(Some),
            }
        })
        .collect();
    let mut diagnostics = AnalysisDiagnostics::default();
    for batch in per_app?.into_iter().flatten() {
        diagnostics.append(batch);
    }
    if !defer_suppression {
        super::suppress_rule_findings_with_sources(root, &mut diagnostics.findings, sources);
        super::suppress_rule_findings_with_sources(root, &mut diagnostics.advisories, sources);
    }
    Ok(sorted(diagnostics))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

mod applications;
pub(crate) use applications::{classified_applications, FileRuleInputs};
pub(crate) use no_mistakes_rule_kernel::file_diagnostics::ClassifiedInputFindings;
