//! Shared file-selection, session-capture, and suppression driver for graph-backed React rules.

use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::rules::analysis_policy::unanalyzable_or_advise;
use no_mistakes_core::codebase::rules::{
    selected_rule_files_matching_with_sources, sort_findings, suppress_rule_findings_with_sources,
};
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::schema::NoMistakesConfig;
use no_mistakes_core::config::v2::Unanalyzable;
use no_mistakes_core::fx::FxHashSet;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use std::path::{Path, PathBuf};

pub(crate) struct PreparedRuleRun<'a> {
    pub(crate) message: Option<&'a str>,
    pub(crate) policy: Unanalyzable,
    pub(crate) selected: Vec<PathBuf>,
}

pub(crate) fn prepare_runs<'a>(
    rule_id: &str,
    extensions: &[&str],
    root: &Path,
    config: &'a NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
) -> Result<(Vec<PreparedRuleRun<'a>>, FxHashSet<PathBuf>)> {
    let mut runs = Vec::new();
    let mut all_selected = FxHashSet::default();
    for rule in config.rule_applications(rule_id) {
        let policy = unanalyzable_or_advise(config, rule)?;
        let selected = selected_rule_files_matching_with_sources(
            root,
            config,
            rule,
            files,
            sources,
            |path| {
                path.extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| extensions.contains(&ext))
            },
        )?;
        all_selected.extend(selected.iter().cloned());
        runs.push(PreparedRuleRun {
            message: rule.message.as_deref(),
            policy,
            selected,
        });
    }
    Ok((runs, all_selected))
}

pub(crate) struct RunContext<'a> {
    pub(crate) rule_id: &'static str,
    pub(crate) root: &'a Path,
    pub(crate) sources: &'a SourceStore,
    pub(crate) session: Option<&'a AnalysisSession>,
    pub(crate) defer_suppression: bool,
    pub(crate) dedup: bool,
}

pub(crate) fn finish_runs(
    ctx: &RunContext<'_>,
    runs: Vec<PreparedRuleRun<'_>>,
    check_one: impl Fn(&Path, Option<&str>, Unanalyzable) -> Result<AnalysisDiagnostics>,
) -> Result<AnalysisDiagnostics> {
    let mut diagnostics = AnalysisDiagnostics::default();
    for run in runs {
        for path in run.selected {
            let result = check_one(&path, run.message, run.policy);
            if let Some(session) = ctx.session {
                if let Some(chunk) = session.capture_check_result(ctx.rule_id, result)? {
                    diagnostics.append(chunk);
                }
            } else {
                diagnostics.append(result?);
            }
        }
    }
    if !ctx.defer_suppression {
        suppress_rule_findings_with_sources(ctx.root, &mut diagnostics.findings, ctx.sources);
        suppress_rule_findings_with_sources(ctx.root, &mut diagnostics.advisories, ctx.sources);
    }
    sort_findings(&mut diagnostics.findings);
    sort_findings(&mut diagnostics.advisories);
    if ctx.dedup {
        diagnostics.findings.dedup();
        diagnostics.advisories.dedup();
    }
    Ok(diagnostics)
}
