use crate::codebase::ts_source::relative_slash_path;
use crate::config::{resolve, v2::NoMistakesConfig};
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
        let mut compiled = compile_options(&opts)?;
        compiled.config = super::config_diagnostic::config_entries(root, config, sources, rule);
        findings.extend(super::allow_audit::missing_file_findings(
            root,
            config,
            rule,
            sources,
            "allow",
            opts.allow.iter().map(|file| {
                let path =
                    crate::codebase::ts_resolver::normalize_path(&resolve(root, Path::new(file)));
                let rel = relative_slash_path(root, &path);
                (
                    if compiled.includes(&rel) {
                        file.clone()
                    } else {
                        String::new()
                    },
                    file.clone(),
                )
            }),
        ));
        let files =
            super::selected_rule_files_with_sources(root, config, rule, all_files, sources)?;
        let files: Vec<PathBuf> = files
            .into_iter()
            .filter(|path| compiled.includes(&relative_slash_path(root, path)))
            .collect();
        findings.extend(scan(root, &compiled, &files, sources));
    }
    super::sort_findings(&mut findings);
    Ok(findings)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
