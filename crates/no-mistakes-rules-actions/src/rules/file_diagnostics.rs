use super::host::ActionsRuleHost;
use anyhow::Result;
use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use no_mistakes_rule_kernel::config::rules::RuleDef;
use no_mistakes_rule_kernel::file_diagnostics::{
    self, route_application, AnalysisDiagnostics, InputUncertainty,
};
use no_mistakes_rule_kernel::finding::{sort_findings, RuleFinding};
use no_mistakes_rule_kernel::source_access::invalid_utf8;
use no_mistakes_rule_kernel::suppression::suppress_rule_findings_with_sources;
use std::path::Path;

pub(crate) use no_mistakes_rule_kernel::file_diagnostics::sorted;

pub(crate) fn prefix_findings(rule: &RuleDef, findings: &mut [RuleFinding]) {
    if let Some(message) = rule.message.as_deref() {
        for finding in findings {
            finding.message = with_message(Some(message), std::mem::take(&mut finding.message));
        }
    }
}

pub(crate) fn prefix_diagnostics(rule: &RuleDef, diagnostics: &mut AnalysisDiagnostics) {
    prefix_findings(rule, &mut diagnostics.findings);
    prefix_findings(rule, &mut diagnostics.advisories);
}

pub(crate) fn application(
    host: &impl ActionsRuleHost,
    rule: &RuleDef,
    mut findings: Vec<RuleFinding>,
    defer_suppression: bool,
    uncertainty: InputUncertainty,
) -> Result<AnalysisDiagnostics> {
    let root = host.root();
    if !defer_suppression {
        suppress_rule_findings_with_sources(root, &mut findings, host);
        findings.retain(|finding| {
            if finding.target.as_deref() != Some("unanalyzable") {
                return true;
            }
            let path = host.resolve_path(Path::new(&finding.file));
            if let Err(error) = host.read_path(&path) {
                let mut candidate = vec![finding.clone()];
                if let Some(utf8) = invalid_utf8(&error) {
                    host.suppress_with_source(
                        &mut candidate,
                        &String::from_utf8_lossy(utf8.as_bytes()),
                    );
                }
                return !candidate.is_empty();
            }
            true
        });
    }
    let policy = host.effective_rule_analysis(rule)?.unanalyzable;
    Ok(route_application(
        policy,
        rule.message.as_deref(),
        findings,
        |finding| match uncertainty {
            InputUncertainty::Read => host
                .read_path(&host.resolve_path(Path::new(&finding.file)))
                .is_err(),
            InputUncertainty::ReadOrParse => true,
        },
    ))
}

/// Apply the comments of one checked file to the findings on that file only.
///
/// Findings on config entries keep the comments of the config, and are dropped when the
/// checked file is disabled for the rule: nothing was checked that could use the entry.
pub(crate) fn suppress_checked_file(
    host: &impl ActionsRuleHost,
    (path, rel): (&Path, &str),
    disabled: bool,
    defer_suppression: bool,
    findings: &mut Vec<RuleFinding>,
) {
    let (mut own, entries): (Vec<_>, Vec<_>) = std::mem::take(findings)
        .into_iter()
        .partition(|finding| finding.file == rel);
    if !defer_suppression {
        host.suppress_for_path(path, &mut own);
    }
    findings.extend(own);
    if !disabled {
        findings.extend(entries);
    }
}

pub(crate) fn run_rule_applications(
    host: &impl ActionsRuleHost,
    rule_id: &str,
    check: impl Fn(&RuleDef) -> Result<Vec<RuleFinding>> + Sync + Send,
) -> Result<Vec<RuleFinding>> {
    use rayon::prelude::*;
    let groups: Result<Vec<_>> = host
        .rule_applications(rule_id)
        .into_par_iter()
        .map(check)
        .collect();
    let mut findings: Vec<_> = groups?.into_iter().flatten().collect();
    sort_findings(&mut findings);
    Ok(findings)
}

pub(crate) fn finish_diagnostics(
    host: &impl ActionsRuleHost,
    mut diagnostics: AnalysisDiagnostics,
    defer_suppression: bool,
) -> AnalysisDiagnostics {
    let root = host.root();
    if !defer_suppression {
        suppress_rule_findings_with_sources(root, &mut diagnostics.findings, host);
        suppress_rule_findings_with_sources(root, &mut diagnostics.advisories, host);
    }
    file_diagnostics::sorted(diagnostics)
}

pub(crate) fn collect_config_errors(
    host: &impl ActionsRuleHost,
    config_path: Option<&Path>,
    rule_id: &str,
    collect_app_errors: &(impl Fn(&RuleDef) -> Result<std::collections::BTreeSet<String>> + Sync),
    errors: &mut Vec<String>,
) {
    host.collect_config_errors(config_path, rule_id, collect_app_errors, errors);
}

pub(crate) fn collect_filter_and_option_errors<O: serde::de::DeserializeOwned + Default>(
    host: &impl ActionsRuleHost,
    rule: &RuleDef,
    collect: impl FnOnce(&O, &mut std::collections::BTreeSet<String>),
) -> Result<std::collections::BTreeSet<String>> {
    let mut app_errors = std::collections::BTreeSet::new();
    if let Err(error) = host.rule_path_filter(rule) {
        app_errors.insert(format!("{error:#}"));
    }
    let options = rule.strict_rule_options::<O>()?;
    collect(&options, &mut app_errors);
    Ok(app_errors)
}
