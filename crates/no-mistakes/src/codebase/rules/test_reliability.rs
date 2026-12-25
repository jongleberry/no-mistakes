use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::rules::{allow_audit::is_literal_file, path_filter::GlobMatcher};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub(crate) use no_mistakes_rules_testing::test_reliability::{
    ast, options, Location, Shape, SourceDemand,
};
use no_mistakes_rules_testing::test_reliability::{
    findings_for, workflow, Allowlist, RetryOptions, SerialOptions,
};
pub use no_mistakes_rules_testing::test_reliability::{PLAYWRIGHT_NO_SERIAL, TEST_NO_RETRIES};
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
    pub(crate) snapshot: &'a crate::codebase::ts_source::VisiblePathSnapshot,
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
        let audit = super::allow_audit::ExceptionAudit::new_files(
            inputs.root,
            config,
            rule,
            inputs.sources,
            "allowlist",
            allowlist
                .selectors
                .iter()
                .map(|selector| {
                    // Only a path without glob syntax names a file that can be deleted.
                    let file = Some(selector.path()).filter(|path| is_literal_file(path));
                    (selector.label(), file.map(str::to_owned).into_iter().collect())
                }),
        );
        let ctx = RuleContext {
            audit: &audit,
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
                let native_file = paths.native(path, rule);
                if source.is_none() && !workflow_file && !native_file {
                    return Ok(None);
                }
                let relative = relative_slash_path(inputs.root, path);
                let exempt = allowlist.paths.is_match(&relative);
                if exempt
                    && source.is_some()
                    && inputs
                        .facts
                        .and_then(|map| map.ts.get(path))
                        .is_none_or(|facts| facts.parse_error.is_some())
                {
                    return Ok(None);
                }
                let result = if let Some(source) = source {
                    source_findings(path, &relative, &inputs, &ctx, source)
                } else {
                    let collected = if native_file {
                        collect_native(path, inputs.sources)
                    } else {
                        collect_workflow(path, inputs.sources, &test_commands)
                            .map_err(|err| err.to_string())
                    };
                    collected
                        .map(|locations| {
                            audit.checked(path);
                            let findings = findings_for(
                                &relative,
                                rule_id,
                                max_retries,
                                &allowlist,
                                locations.iter(),
                            );
                            if !findings.is_empty() && ctx.suppress(&relative, None) {
                                return Vec::new();
                            }
                            findings
                        })
                        .or_else(|error| {
                            if exempt {
                                return Ok(Vec::new());
                            }
                            unreadable(&inputs, path, &relative, rule_id, error)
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
                finding.message = with_message(Some(message), std::mem::take(&mut finding.message));
            }
        }
        findings.extend(audit.finish_scoped(
            inputs.sources,
            || super::selected_files::coverage_scope(inputs.root, config, rule, inputs.sources),
            || inputs.snapshot.git_index_paths_for(inputs.root),
            |path| {
                paths
                    .source(inputs.root, path, rule, &factory_files)
                    .is_some()
                    || (rule_id == TEST_NO_RETRIES && (paths.workflow(path) || paths.native(path, rule)))
            },
            |index, path| match &allowlist.selectors[index] {
                options::Selector::Path(pattern) => {
                    pattern.is_match(relative_slash_path(inputs.root, path))
                }
                options::Selector::Project(_) => true,
            },
        )?);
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

fn collect_native(path: &Path, sources: &SourceStore) -> std::result::Result<Vec<Location>, String> {
    let source = sources.read_path(path).map_err(|err| err.to_string())?;
    no_mistakes_rules_testing::test_reliability::native::collect(path, &source)
}
