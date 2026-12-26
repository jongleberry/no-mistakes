use anyhow::Result;
use no_mistakes::codebase::rules::{self, analysis_policy::AnalysisDiagnostics};
use no_mistakes::config::v2::NoMistakesConfig;
use std::path::{Path, PathBuf};

pub(super) fn run(
    root: &Path,
    config: &NoMistakesConfig,
    enabled: bool,
    files: &[PathBuf],
    prepared: rules::filesystem_dispatch::PreparedFilesystemRuleInputs<'_>,
    facts: Option<&no_mistakes::codebase::check_facts::CheckFactMap>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let run_safety = enabled && rules::rule_enabled(config, rules::DYNAMODB_ACCESS_SAFETY);
    let run_budgets = enabled && rules::rule_enabled(config, rules::DYNAMODB_ACCESS_BUDGETS);
    if !run_safety && !run_budgets {
        return super::terraform::run(
            root,
            config,
            enabled,
            files,
            prepared,
            facts,
            defer_suppression,
        );
    }
    let mut output = AnalysisDiagnostics::default();
    if run_safety {
        output.append(no_mistakes::perf_trace::filesystem_rule(
            rules::DYNAMODB_ACCESS_SAFETY,
            || {
                rules::dynamodb_access_safety::diagnostics_prepared(
                    root,
                    config,
                    files,
                    facts,
                    &prepared.sources,
                    prepared.session,
                    defer_suppression,
                )
            },
        )?);
    }
    if run_budgets {
        output.append(no_mistakes::perf_trace::filesystem_rule(
            rules::DYNAMODB_ACCESS_BUDGETS,
            || {
                rules::dynamodb_access_budgets::diagnostics_prepared(
                    root,
                    config,
                    files,
                    &prepared.sources,
                    prepared.session,
                    defer_suppression,
                )
            },
        )?);
    }
    let mut remaining = config.clone();
    super::handled::mark(&mut remaining, |id| {
        id == rules::DYNAMODB_ACCESS_SAFETY || id == rules::DYNAMODB_ACCESS_BUDGETS
    });
    output.append(super::terraform::run(
        root,
        &remaining,
        enabled,
        files,
        prepared,
        facts,
        defer_suppression,
    )?);
    no_mistakes::codebase::rules::analysis_policy::dedup_findings(&mut output.findings);
    output.advisories.sort();
    output.advisories.dedup();
    Ok(output)
}
