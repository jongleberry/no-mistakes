use super::super::complexity::{is_ts_source, ComplexityDemand};
use super::{PatchScope, RULE_ID};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::rules::changed_lines::{changed_lines_cached, ChangedLinesSpec};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_testing_engine::coverage_patch::{CoveragePatchRuleOptions, LcovProviderMode};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Share the TS/JS pass for baseline declarations and provider-specific lines.
pub(in crate::codebase::rules) fn add_demands(
    root: &Path,
    config: &NoMistakesConfig,
    files: &[PathBuf],
    session: Option<&AnalysisSession>,
    demands: &mut BTreeMap<PathBuf, ComplexityDemand>,
) -> Result<()> {
    let declarations = config.baseline_ratchet.is_some() && config.rule_is_advisory(RULE_ID);
    let rules = config.rule_applications(RULE_ID);
    if !declarations
        && !rules
            .iter()
            .any(|rule| rule.options.get("lcovProviders").is_some())
    {
        return Ok(());
    }
    let root = normalize_path(root);
    let mut scope = PatchScope::new(files);
    for rule in rules {
        let paths = scope.take(&root, config, rule)?;
        if !paths.iter().any(|path| is_ts_source(path)) {
            continue;
        }
        let Ok(options) = rule
            .strict_rule_options::<CoveragePatchRuleOptions>()
            .and_then(CoveragePatchRuleOptions::validate)
        else {
            continue;
        };
        let structural_lines = !options.lcov_providers.is_empty() && options.head.is_none();
        let reexport_lines =
            structural_lines && options.lcov_provider_mode == LcovProviderMode::ExecutableLines;
        if !declarations && !structural_lines {
            continue;
        }
        let spec = ChangedLinesSpec {
            base: &options.base,
            head: options.head.as_deref(),
            ignore_whitespace_eol: options.ignore_whitespace_eol,
        };
        let Ok(changed) = changed_lines_cached(session, &root, spec, &paths, RULE_ID) else {
            continue;
        };
        for path in paths.into_iter().filter(|path| {
            is_ts_source(path)
                && changed
                    .get(&relative_slash_path(&root, path))
                    .is_some_and(|lines| !lines.added.is_empty())
        }) {
            demands
                .entry(normalize_path(&path))
                .or_default()
                .include(ComplexityDemand {
                    declarations,
                    structural_lines,
                    reexport_lines,
                    ..ComplexityDemand::default()
                });
        }
    }
    Ok(())
}
