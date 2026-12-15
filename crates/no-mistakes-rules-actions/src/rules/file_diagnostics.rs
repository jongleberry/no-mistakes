use super::host::ActionsRuleHost;
use anyhow::Result;
use no_mistakes_rule_kernel::config::rules::RuleDef;
use no_mistakes_rule_kernel::file_diagnostics::{
    self, route_application, AnalysisDiagnostics, InputUncertainty,
};
use no_mistakes_rule_kernel::finding::{sort_findings, RuleFinding};
use no_mistakes_rule_kernel::source_access::invalid_utf8;
use no_mistakes_rule_kernel::suppression::suppress_rule_findings_with_sources;
use std::path::Path;

pub(crate) use no_mistakes_rule_kernel::file_diagnostics::sorted;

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
