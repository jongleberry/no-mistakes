use super::DomainCheckInputs;
use crate::check_tasks::CheckTask;
use anyhow::Result;
use no_mistakes::codebase::rules::{self, RuleFinding};
use no_mistakes::codebase::ts_source::SourceStore;
use no_mistakes::config::v2::NoMistakesConfig;
use std::borrow::Cow;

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
    inputs: &DomainCheckInputs<'_>,
) -> Result<CheckTask<Vec<RuleFinding>>> {
    let mut task = filesystem_rules?;
    let result =
        no_mistakes::perf_trace::filesystem_rule(rules::TEST_NO_LIVE_REPOSITORY_SCAN, || {
            rules::test_no_live_repository_scan::check_rust(
                inputs.root,
                inputs.config,
                inputs.discovered_files,
                &inputs.sources,
                inputs.defer_suppression,
            )
        });
    if let Some(diagnostics) = inputs
        .session
        .capture_check_result(rules::TEST_NO_LIVE_REPOSITORY_SCAN, result)?
    {
        task.findings.extend(diagnostics.findings);
        task.findings.sort();
        task.pre_suppressed.extend(diagnostics.suppressed);
        task.advisories.extend(diagnostics.advisories);
        task.advisories.sort();
    }
    Ok(task)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
