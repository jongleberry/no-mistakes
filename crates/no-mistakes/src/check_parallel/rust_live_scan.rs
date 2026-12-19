use crate::check_tasks::CheckTask;
use anyhow::Result;
use no_mistakes::codebase::rules::{self, RuleFinding};
use no_mistakes::codebase::ts_source::SourceStore;
use no_mistakes::config::v2::NoMistakesConfig;
use std::borrow::Cow;
use std::path::{Path, PathBuf};

pub(super) fn split_config<'a>(
    config: &'a NoMistakesConfig,
    filesystem_rules_enabled: bool,
    sources: &SourceStore,
) -> (Cow<'a, NoMistakesConfig>, bool) {
    if !filesystem_rules_enabled || !sources.has_prepared_rust_scans() {
        return (Cow::Borrowed(config), false);
    }
    let mut remaining = config.clone();
    let mut deferred = false;
    for rule in &mut remaining.rules {
        if rule.enabled
            && rule.rule == rules::TEST_NO_LIVE_REPOSITORY_SCAN
            && rule
                .options
                .get("language")
                .and_then(serde_yaml::Value::as_str)
                == Some("rust")
        {
            rule.enabled = false;
            deferred = true;
        }
    }
    if deferred {
        (Cow::Owned(remaining), true)
    } else {
        (Cow::Borrowed(config), false)
    }
}

pub(super) fn append_deferred(
    filesystem_rules: Result<CheckTask<Vec<RuleFinding>>>,
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<CheckTask<Vec<RuleFinding>>> {
    let mut task = filesystem_rules?;
    let diagnostics =
        no_mistakes::perf_trace::filesystem_rule(rules::TEST_NO_LIVE_REPOSITORY_SCAN, || {
            rules::test_no_live_repository_scan::check_rust(
                root,
                config,
                files,
                sources,
                defer_suppression,
            )
        })?;
    task.findings.extend(diagnostics.findings);
    task.pre_suppressed.extend(diagnostics.suppressed);
    task.advisories.extend(diagnostics.advisories);
    Ok(task)
}
