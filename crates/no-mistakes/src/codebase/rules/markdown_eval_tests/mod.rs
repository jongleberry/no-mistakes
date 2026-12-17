use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::markdown_eval_tests::{compile_options, scan};
pub use no_mistakes_rules_quality::markdown_eval_tests::{Options, RULE_ID};
use std::path::{Path, PathBuf};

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
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<Vec<RuleFinding>> {
    let mut findings = Vec::new();
    for rule in config.rule_applications(RULE_ID) {
        let opts: Options = rule.try_rule_options()?;
        let compiled = compile_options(&opts)?;
        let audit = super::allow_audit::AllowAudit::new_files(
            root,
            config,
            rule,
            Some(sources),
            "allow",
            opts.allow.len(),
        );
        let files =
            super::selected_rule_files_with_sources(root, config, rule, all_files, sources)?;
        let files: Vec<PathBuf> = files
            .into_iter()
            .filter(|path| compiled.includes(&relative_slash_path(root, path)))
            .collect();
        let checked = files
            .iter()
            .map(|path| relative_slash_path(root, path))
            .collect::<std::collections::BTreeSet<_>>();
        findings.extend(scan(root, &compiled, &files, sources, &audit.usage));
        findings.extend(audit.finish_files(
            |index| compiled.analysis_complete() && checked.contains(&opts.allow[index]),
            |index| {
                if compiled.includes(&opts.allow[index]) {
                    opts.allow[index].clone()
                } else {
                    String::new()
                }
            },
            |index| opts.allow[index].clone(),
        ));
    }
    super::sort_findings(&mut findings);
    Ok(findings)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
