use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::rules::path_filter::GlobMatcher;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub(crate) use no_mistakes_rules_testing::test_reliability::{
    ast, options, Location, Shape, SourceDemand,
};
pub use no_mistakes_rules_testing::test_reliability::{PLAYWRIGHT_NO_SERIAL, TEST_NO_RETRIES};
use no_mistakes_rules_testing::test_reliability::{
    findings_for, workflow, Allowlist, RetryOptions, SerialOptions,
};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

mod findings;
mod scope;
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

use findings::{source_findings, unreadable, RuleContext};
pub use scope::required_files;

pub(crate) fn configured(config: &NoMistakesConfig) -> bool {
    super::rule_enabled(config, TEST_NO_RETRIES)
        || super::rule_enabled(config, PLAYWRIGHT_NO_SERIAL)
}

pub(crate) struct Inputs<'a> {
    pub(crate) root: &'a Path,
    pub(crate) files: &'a [PathBuf],
    pub(crate) sources: &'a SourceStore,
    pub(crate) facts: Option<&'a CheckFactMap>,
    pub(crate) session: Option<&'a AnalysisSession>,
}

pub(crate) fn check_prepared(
    rule_id: &str,
    config: &NoMistakesConfig,
    inputs: Inputs<'_>,
) -> Result<Vec<RuleFinding>> {
    let paths = scope::ConfigPaths::new(inputs.root, config)?;
    super::run_rule_applications(config, rule_id, |rule| {
        let (max_retries, allowlist, test_commands, factory_files, fixtures) =
            if rule_id == TEST_NO_RETRIES {
                let options: RetryOptions = rule.try_rule_options()?;
                options::validate_test_commands(&options.test_commands)?;
                let factory_files = options.factory_files()?;
                (
                    options.max_retries,
                    options.allowlist,
                    options.test_commands,
                    factory_files,
                    options.fixtures,
                )
            } else {
                let options: SerialOptions = rule.try_rule_options()?;
                (
                    0,
                    options.allowlist,
                    Vec::new(),
                    GlobMatcher::new(&[], rule_id)?,
                    options.fixtures,
                )
            };
        let allowlist = Allowlist::compile(rule_id, allowlist)?;
        let fixtures = options::compile_fixtures(rule_id, fixtures)?;
        let ctx = RuleContext {
            id: rule_id,
            max_retries,
            allowlist: &allowlist,
            fixtures: &fixtures,
        };
        let files = super::selected_rule_files_with_sources(
            inputs.root,
            config,
            rule,
            inputs.files,
            inputs.sources,
        )?;
        let findings: Result<Vec<_>> = files
            .par_iter()
            .map(|path| {
                let source = paths.source(inputs.root, path, rule, &factory_files);
                let workflow_file = rule_id == TEST_NO_RETRIES && paths.workflow(path);
                if source.is_none() && !workflow_file {
                    return Ok(None);
                }
                let relative = relative_slash_path(inputs.root, path);
                if allowlist.paths.is_match(&relative) {
                    return Ok(None);
                }
                let result = if let Some(source) = source {
                    source_findings(path, &relative, &inputs, &ctx, source)
                } else {
                    collect_workflow(path, inputs.sources, &test_commands)
                        .map(|locations| {
                            findings_for(
                                &relative,
                                rule_id,
                                max_retries,
                                &allowlist,
                                locations.iter(),
                            )
                        })
                        .or_else(|error| {
                            unreadable(&inputs, path, &relative, rule_id, error.to_string())
                        })
                };
                if let Some(session) = inputs.session {
                    session.capture_check_result(rule_id, result)
                } else {
                    result.map(Some)
                }
            })
            .collect();
        let mut findings: Vec<_> = findings?.into_iter().flatten().flatten().collect();
        if let Some(message) = &rule.message {
            for finding in &mut findings {
                finding.message.clone_from(message);
            }
        }
        Ok(findings)
    })
}

fn collect_workflow(
    path: &Path,
    sources: &SourceStore,
    commands: &[Vec<String>],
) -> Result<Vec<Location>> {
    let document = sources.parse_yaml_path(path)?;
    let source = sources.read_path(path)?;
    Ok(workflow::collect_from_parsed(&document, &source, commands))
}
