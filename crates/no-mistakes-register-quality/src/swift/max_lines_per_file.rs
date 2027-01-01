use anyhow::Result;
use no_mistakes_core::codebase::rules::{
    file_allowed_by_roots_and_skip, file_diagnostics, path_filter, skip_dir_set, target_roots,
};
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::{discover_with_extensions, SourceStore};
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
pub use no_mistakes_rules_quality::swift_max_lines_per_file::RULE_ID;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub mod prepared;
mod scan;

use prepared::{is_swift_file, PreparedRule};
use scan::scan;

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let normalized_root = normalize_path(root);
    let root = normalized_root.as_path();
    let mut roots = BTreeSet::new();
    for rule in config.rule_applications(RULE_ID) {
        let opts = rule.try_rule_options()?;
        roots.extend(PreparedRule::new(&opts, root, &target_roots(root, config, rule))?.roots);
    }
    let mut files: Vec<_> = roots
        .into_iter()
        .flat_map(|root| {
            discover_with_extensions(&root, &config.filesystem.skip_directories, &["swift"])
        })
        .collect();
    files.sort();
    files.dedup();
    let sources =
        no_mistakes_core::codebase::rules::source_access::complete_source_store_for_files(&files);
    diagnostics_with_files_and_sources(root, config, &files, &sources, false)
        .map(|output| output.findings)
}

pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let skip = skip_dir_set(config);
    let mut diagnostics = AnalysisDiagnostics::default();
    for rule in config.rule_applications(RULE_ID) {
        let opts = rule.try_rule_options()?;
        let mut prepared = PreparedRule::new(&opts, root, &target_roots(root, config, rule))?;
        prepared.allow.setup(root, config, rule, sources);
        let files: Vec<PathBuf> = all_files
            .iter()
            .filter(|path| {
                is_swift_file(path)
                    && file_allowed_by_roots_and_skip(root, &skip, path, &prepared.roots)
                    && !prepared.is_excluded(root, path)
            })
            .cloned()
            .collect();
        let files = path_filter::filter_rule_files(root, config, rule, &files)?;
        let mut findings = scan(root, &prepared, &files, sources);
        findings.extend(prepared.allow.finish(root, sources));
        diagnostics.append(file_diagnostics::application(
            root,
            sources,
            config,
            rule,
            findings,
            defer_suppression,
            file_diagnostics::InputUncertainty::ReadOrParse,
        )?);
    }
    Ok(file_diagnostics::sorted(diagnostics))
}

#[cfg(test)]
mod tests;
