use super::findings::{source_findings, RuleContext};
use super::unread::unreadable;
use super::{options, scope::ConfigPaths, Allowlist, Inputs, TEST_NO_RETRIES};
use anyhow::Result;
use no_mistakes_core::codebase::ci_workflows::WorkflowYamlSource;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::schema::RuleDef;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::path_filter::GlobMatcher;
use no_mistakes_rules_testing::test_reliability::options::{RetryOptions, SerialOptions};
use no_mistakes_rules_testing::test_reliability::{findings_for, native, workflow, Location};
use std::path::Path;

pub(super) fn collect_workflow(
    path: &Path,
    sources: &SourceStore,
    commands: &[Vec<String>],
) -> Result<Vec<Location>> {
    let document = sources
        .parse_workflow_yaml(path)
        .map_err(|error| anyhow::anyhow!(error.message))?;
    let source = sources.read_path(path)?;
    Ok(workflow::collect_from_parsed(&document, &source, commands))
}

pub(super) fn collect_native(
    path: &Path,
    sources: &SourceStore,
) -> std::result::Result<Vec<Location>, String> {
    let source = sources.read_path(path).map_err(|err| err.to_string())?;
    native::collect(path, &source)
}

pub(super) struct RuleSettings {
    pub(super) max_retries: u64,
    pub(super) allowlist: Allowlist,
    pub(super) test_commands: Vec<Vec<String>>,
    pub(super) factory_files: GlobMatcher,
    pub(super) fixtures: Vec<options::FixtureExportEntry>,
}

pub(super) fn rule_settings(rule_id: &str, rule: &RuleDef) -> Result<RuleSettings> {
    if rule_id == TEST_NO_RETRIES {
        let options: RetryOptions = rule.try_rule_options()?;
        options::validate_test_commands(&options.test_commands)?;
        let factory_files = options.factory_files()?;
        Ok(RuleSettings {
            max_retries: options.max_retries,
            allowlist: Allowlist::compile(rule_id, options.allowlist)?,
            test_commands: options.test_commands,
            factory_files,
            fixtures: options.fixtures,
        })
    } else {
        let options: SerialOptions = rule.try_rule_options()?;
        Ok(RuleSettings {
            max_retries: 0,
            allowlist: Allowlist::compile(rule_id, options.allowlist)?,
            test_commands: Vec::new(),
            factory_files: GlobMatcher::new(&[], rule_id)?,
            fixtures: options.fixtures,
        })
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "single-file worker shares prepared rule context and file scope"
)]
pub(super) fn check_file(
    path: &Path,
    rule_id: &str,
    rule: &RuleDef,
    paths: &ConfigPaths,
    inputs: &Inputs<'_>,
    ctx: &RuleContext<'_>,
    factory_files: &GlobMatcher,
    test_commands: &[Vec<String>],
) -> Result<Option<AnalysisDiagnostics>> {
    let source = paths.source(inputs.root, path, rule, factory_files);
    let workflow_file = rule_id == TEST_NO_RETRIES && paths.workflow(path);
    let native_file = paths.native(path, rule);
    if source.is_none() && !workflow_file && !native_file {
        return Ok(None);
    }
    let relative = relative_slash_path(inputs.root, path);
    let exempt = ctx.allowlist.paths.is_match(&relative);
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
        source_findings(path, &relative, inputs, ctx, source)
    } else {
        let collected = if native_file {
            collect_native(path, inputs.sources)
        } else {
            collect_workflow(path, inputs.sources, test_commands).map_err(|err| err.to_string())
        };
        collected
            .map(|locations| {
                ctx.audit.checked(path);
                let findings = findings_for(
                    &relative,
                    rule_id,
                    ctx.max_retries,
                    ctx.allowlist,
                    locations.iter(),
                );
                if !findings.is_empty() && ctx.suppress(&relative, None) {
                    Vec::new()
                } else {
                    findings
                }
            })
            .or_else(|error| {
                if exempt {
                    Ok(Vec::new())
                } else {
                    unreadable(inputs, path, &relative, rule_id, error)
                }
            })
            .map(|findings| AnalysisDiagnostics {
                findings,
                ..Default::default()
            })
    };
    if let Some(session) = inputs.session {
        session.capture_check_result(rule_id, result)
    } else {
        result.map(Some)
    }
}
