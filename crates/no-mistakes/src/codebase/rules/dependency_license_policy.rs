use no_mistakes_rule_kernel::config::rules::entry_message::with_message;
use super::{sort_findings, suppress_rule_findings_with_sources};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::{file_diagnostics::AnalysisDiagnostics, finding::RuleFinding};
use std::path::{Path, PathBuf};

mod evaluate;
mod findings;
mod input;
mod matching;
mod options;

pub(in crate::codebase::rules) use options::validate_rule;

pub const RULE_ID: &str = "dependency-license-policy";

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let root = crate::codebase::ts_resolver::normalize_path(root);
    super::check_sourced_standalone(&root, config, check_with_files)
}

super::diagnostic_source_rule_entrypoints!();

pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    _files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut output = AnalysisDiagnostics::default();
    for rule in config.rule_applications(RULE_ID) {
        let raw: options::Options = rule.strict_rule_options()?;
        let mut opts = options::compile(raw)?;
        opts.config = super::config_diagnostic::config_entries(root, config, sources, rule);
        let unanalyzable = config.effective_rule_analysis(rule)?.unanalyzable;
        let filter = super::path_filter::RulePathFilter::new(root, config, rule)?;
        let normalized_root = crate::codebase::ts_resolver::normalize_path(root);
        let path = crate::codebase::ts_resolver::normalize_path(&crate::config::resolve(
            &normalized_root,
            Path::new(&opts.input_path),
        ));
        if path.strip_prefix(&normalized_root).is_ok() && !filter.is_match(&path) {
            continue;
        }
        let rel = relative_slash_path(&normalized_root, &path);

        let mut app = AnalysisDiagnostics::default();
        if let Some(packages) = input::load_packages(
            &path,
            &rel,
            opts.input_format,
            sources,
            unanalyzable,
            &mut app,
        ) {
            evaluate::evaluate_packages(&rel, &packages, &opts, &mut app);
        }
        if let Some(message) = &rule.message {
            for item in app.findings.iter_mut().chain(&mut app.advisories) {
                item.message = with_message(Some(message), std::mem::take(&mut item.message));
            }
        }
        output.append(app);
    }
    if !defer_suppression {
        suppress_rule_findings_with_sources(root, &mut output.findings, sources);
        suppress_rule_findings_with_sources(root, &mut output.advisories, sources);
    }
    sort_findings(&mut output.findings);
    sort_findings(&mut output.advisories);
    Ok(output)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
