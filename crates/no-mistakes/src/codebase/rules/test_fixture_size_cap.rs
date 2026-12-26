use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use no_mistakes_rules_testing::test_fixture_size_cap::{
    compile_options, Options, RULE_ID,
};
use no_mistakes_rules_testing::test_fixture_size_cap::scan_file_audited;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(all_files);
    check_with_files_and_sources(root, config, all_files, &sources, false, None)
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
    session: Option<&crate::codebase::analysis_session::AnalysisSession>,
) -> Result<Vec<RuleFinding>> {
    super::selected_files::run_parallel_rule_applications(config, RULE_ID, &|rule| {
        let opts: Options = rule.try_rule_options()?;
        let compiled = compile_options(&opts)?;
        if compiled.threshold.is_none() {
            return Ok(Vec::new());
        }
        let selectors: Vec<_> = opts.exemptions.iter().map(u64::to_string).collect();
        let audit = super::allow_audit::ExceptionAudit::new(
            root, config, rule, sources, "exemptions", &selectors,
        );
        let target_roots = super::target_roots(root, config, rule);
        let skip = super::skip_dir_set(config);
        let files: Vec<PathBuf> = all_files
            .iter()
            .filter(|path| super::file_allowed_by_roots_and_skip(root, &skip, path, &target_roots))
            .cloned()
            .collect();
        let files = super::path_filter::filter_rule_files(root, config, rule, &files)?;
        let mut findings: Vec<_> = files
            .par_iter()
            .filter_map(|path| {
                let findings = scan_file_audited(root, path, &compiled, sources, Some(&audit.audit.usage))?;
                audit.checked(path);
                Some(findings)
            })
            .flatten()
            .collect();
        if let Some(message) = rule.message.as_deref() {
            for finding in &mut findings {
                finding.message = with_message(Some(message), std::mem::take(&mut finding.message));
            }
        }
        if !defer_suppression {
            super::suppression::suppress_rule_findings_with_sources(root, &mut findings, sources);
        }
        findings.extend(audit.finish_application(
            root, config, rule, sources, session, |path| compiled.includes(root, path),
        )?);
        Ok(findings)
    })
}

#[cfg(test)]
mod tests;
