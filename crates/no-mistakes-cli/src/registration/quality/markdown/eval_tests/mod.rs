use anyhow::Result;
use no_mistakes_core::codebase::rules::{
    allow_audit, config_diagnostic, selected_rule_files_with_sources, sort_findings,
};
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::{resolve, v2::NoMistakesConfig};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rules_quality::markdown_eval_tests::{compile_options, scan, Options, RULE_ID};
use std::path::{Path, PathBuf};

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
) -> Result<Vec<RuleFinding>> {
    let mut findings = Vec::new();
    for rule in config.rule_applications(RULE_ID) {
        let opts: Options = rule.try_rule_options()?;
        let mut compiled = compile_options(&opts)?;
        compiled.config = config_diagnostic::config_entries(root, config, sources, rule);
        findings.extend(allow_audit::missing_file_findings(
            root,
            config,
            rule,
            sources,
            "allow",
            opts.allow.iter().map(|file| {
                let path = normalize_path(&resolve(root, Path::new(file)));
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
        let files = selected_rule_files_with_sources(root, config, rule, all_files, sources)?;
        let files: Vec<PathBuf> = files
            .into_iter()
            .filter(|path| compiled.includes(&relative_slash_path(root, path)))
            .collect();
        findings.extend(scan(root, &compiled, &files, sources));
    }
    sort_findings(&mut findings);
    Ok(findings)
}
