use super::{rules, NoMistakesConfig, Path, PathBuf, Result};
use no_mistakes::codebase::rules::analysis_policy::AnalysisDiagnostics;
use no_mistakes::codebase::rules::rule_set::{self, PostgresFilesystemRequest};
use std::borrow::Cow;

const MANAGED: &[&str] = &[
    rules::POSTGRES_EXPLAIN_WRITE_ROLLBACK,
    rules::POSTGRES_LOCK_REASON,
];

pub(super) fn run<'a>(
    root: &Path,
    config: &'a NoMistakesConfig,
    files: &[PathBuf],
    sources: &std::sync::Arc<no_mistakes::codebase::ts_source::SourceStore>,
    facts: Option<&no_mistakes::codebase::check_facts::CheckFactMap>,
    defer_suppression: bool,
) -> Result<(Cow<'a, NoMistakesConfig>, AnalysisDiagnostics)> {
    if !MANAGED.iter().any(|rule| rules::rule_enabled(config, rule)) {
        return Ok((Cow::Borrowed(config), AnalysisDiagnostics::default()));
    }
    let mut remaining = config.clone();
    let mut diagnostics = AnalysisDiagnostics::default();
    for &rule_id in MANAGED {
        if rules::rule_enabled(config, rule_id) {
            let result = no_mistakes::perf_trace::filesystem_rule(rule_id, || {
                (rule_set::postgres().run_diagnostics)(PostgresFilesystemRequest {
                    rule_id,
                    root,
                    config,
                    files,
                    sources,
                    facts,
                    import_scope: None,
                    defer_suppression,
                })
                .transpose()
            })?;
            if let Some(output) = result {
                diagnostics.append(output);
                super::handled::mark(&mut remaining, |id| id == rule_id);
            }
        }
    }
    Ok((Cow::Owned(remaining), diagnostics))
}
