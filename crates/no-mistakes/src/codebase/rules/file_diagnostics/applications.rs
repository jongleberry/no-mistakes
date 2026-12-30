use super::{
    application, sorted, AnalysisDiagnostics, ClassifiedInputFindings, InputUncertainty,
    NoMistakesConfig, Path, Result, RuleDef, RuleFinding, SourceStore,
};
use rayon::prelude::*;
use serde::de::DeserializeOwned;
use std::path::PathBuf;

pub struct FileRuleInputs<'a> {
    pub root: &'a Path,
    pub config: &'a NoMistakesConfig,
    pub files: &'a [PathBuf],
    pub sources: &'a SourceStore,
    pub defer_suppression: bool,
}

pub fn classified_applications<O: DeserializeOwned + Default>(
    inputs: FileRuleInputs<'_>,
    rule_id: &str,
    scan: impl Fn(&O, &[PathBuf], &[PathBuf], &[PathBuf]) -> Result<ClassifiedInputFindings> + Sync,
) -> Result<AnalysisDiagnostics> {
    let outputs: Result<Vec<_>> = inputs
        .config
        .rule_applications(rule_id)
        .into_par_iter()
        .map(|rule| {
            let options: O = rule.try_rule_options()?;
            let (scope, roots) = super::super::selected_files::rule_scope_files_with_roots(
                inputs.root,
                inputs.config,
                rule,
                inputs.files,
            );
            let files = super::super::path_filter::filter_rule_files(
                inputs.root,
                inputs.config,
                rule,
                &scope,
            )?;
            let ClassifiedInputFindings {
                findings,
                uncertainty,
            } = scan(&options, &files, &scope, &roots)?;
            let mut diagnostics = application(
                inputs.root,
                inputs.sources,
                inputs.config,
                rule,
                findings,
                inputs.defer_suppression,
                InputUncertainty::Read,
            )?;
            if !uncertainty.is_empty() {
                diagnostics.append(application(
                    inputs.root,
                    inputs.sources,
                    inputs.config,
                    rule,
                    uncertainty,
                    inputs.defer_suppression,
                    InputUncertainty::ReadOrParse,
                )?);
            }
            Ok(diagnostics)
        })
        .collect();
    let mut diagnostics = AnalysisDiagnostics::default();
    for output in outputs? {
        diagnostics.append(output);
    }
    Ok(sorted(diagnostics))
}

pub(super) fn suppress(
    root: &Path,
    sources: &SourceStore,
    findings: &mut Vec<RuleFinding>,
    defer_suppression: bool,
) {
    if !defer_suppression {
        super::super::suppress_rule_findings_with_sources(root, findings, sources);
        findings.retain(|finding| {
            if finding.target.as_deref() != Some("unanalyzable") {
                return true;
            }
            let path = crate::config::resolve(root, Path::new(&finding.file));
            if let Err(error) = sources.read_path(&path) {
                // SourceStore retains invalid bytes in its cached failure; no filesystem retry.
                let mut candidate = vec![finding.clone()];
                super::super::source_access::suppress_invalid_utf8(&mut candidate, &error);
                return !candidate.is_empty();
            }
            true
        });
    }
}

// EntryMessages checks for option-specific guidance before adding the entry message.
pub(crate) fn unprefixed_read_application(
    root: &Path,
    sources: &SourceStore,
    config: &NoMistakesConfig,
    rule: &RuleDef,
    mut findings: Vec<RuleFinding>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    suppress(root, sources, &mut findings, defer_suppression);
    let policy = config.effective_rule_analysis(rule)?.unanalyzable;
    Ok(
        no_mistakes_rule_kernel::file_diagnostics::route_application(
            policy,
            None,
            findings,
            |finding| {
                sources
                    .read_path(&crate::config::resolve(root, Path::new(&finding.file)))
                    .is_err()
            },
        ),
    )
}
