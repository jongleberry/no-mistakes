use super::{rules, NoMistakesConfig, Path, PathBuf, Result};
use no_mistakes::codebase::rules::analysis_policy::AnalysisDiagnostics;
use std::borrow::Cow;

pub(super) fn run<'a>(
    root: &Path,
    config: &'a NoMistakesConfig,
    files: &[PathBuf],
    prepared: &rules::filesystem_dispatch::PreparedFilesystemRuleInputs<'_>,
    facts: Option<&no_mistakes::codebase::check_facts::CheckFactMap>,
    defer_suppression: bool,
) -> Result<(Cow<'a, NoMistakesConfig>, AnalysisDiagnostics)> {
    if !rules::rule_enabled(config, rules::POSTGRES_EXPLAIN_WRITE_ROLLBACK) {
        return Ok((Cow::Borrowed(config), AnalysisDiagnostics::default()));
    }
    let mut remaining = config.clone();
    super::super::handled::mark(&mut remaining, |id| {
        id == rules::POSTGRES_EXPLAIN_WRITE_ROLLBACK
    });
    // With transaction factories or rollback helpers the codebase rules run it, beside the graph.
    if rules::postgres_explain_write_rollback::graph_plan(config).is_some() {
        return Ok((Cow::Owned(remaining), AnalysisDiagnostics::default()));
    }
    let diagnostics =
        no_mistakes::perf_trace::filesystem_rule(rules::POSTGRES_EXPLAIN_WRITE_ROLLBACK, || {
            (rules::rule_set::postgres().run_diagnostics)(
                rules::rule_set::PostgresFilesystemRequest {
                    rule_id: rules::POSTGRES_EXPLAIN_WRITE_ROLLBACK,
                    root,
                    config,
                    files,
                    sources: &prepared.sources,
                    facts,
                    import_scope: None,
                    defer_suppression,
                },
            )
            .transpose()
            .map(Option::unwrap_or_default)
        })?;
    Ok((Cow::Owned(remaining), diagnostics))
}
