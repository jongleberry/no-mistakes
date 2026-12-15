use super::allow_audit::ExceptionAudit;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use no_mistakes_rules_testing::test_email_domain_policy::{
    compile_options, Options, PREFILTER_SKIPS, RULE_ID,
};
use no_mistakes_rules_testing::test_email_domain_policy::{check_file_with_sources, AuditSink};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

struct ExceptionAuditSink<'a>(&'a ExceptionAudit);

impl AuditSink for ExceptionAuditSink<'_> {
    fn checked(&self, path: &Path) {
        self.0.checked(path);
    }

    fn suppress(&self, matches: &mut dyn Iterator<Item = bool>) -> bool {
        self.0.audit.usage.suppress(matches)
    }
}

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(all_files);
    check_with_files_and_sources(root, config, all_files, &sources)
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    super::selected_files::run_parallel_rule_applications(config, RULE_ID, &|rule| {
        let opts: Options = rule.try_rule_options()?;
        anyhow::ensure!(
            opts.banned_domains.is_some(),
            "{RULE_ID}: bannedDomains is required"
        );
        let target_roots = super::target_roots(root, config, rule);
        let skip = super::skip_dir_set(config);
        let files: Vec<PathBuf> = all_files
            .iter()
            .filter(|p| super::file_allowed_by_roots_and_skip(root, &skip, p, &target_roots))
            .cloned()
            .collect();
        let files = super::path_filter::filter_rule_files(root, config, rule, &files)?;
        if opts.banned_domains.as_ref().is_none_or(Vec::is_empty) {
            return Ok(Vec::new());
        }
        let compiled = compile_options(&opts)?;
        let audit = ExceptionAudit::new(
            root,
            config,
            rule,
            sources,
            "allowedEmailPatterns",
            &opts.allowed_email_patterns,
        );
        let sink = ExceptionAuditSink(&audit);
        let mut findings: Vec<_> = files
            .par_iter()
            .flat_map(|path| check_file_with_sources(root, path, &compiled, sources, Some(&sink)))
            .collect();
        findings.extend(audit.finish(sources, |path| {
            let rel = relative_slash_path(root, path);
            compiled.extensions.iter().any(|ext| rel.ends_with(ext))
        }));
        Ok(findings)
    })
}

#[cfg(test)]
mod tests;
