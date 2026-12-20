use crate::codebase::ts_source::{discover_with_extensions, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub(in crate::codebase::rules) mod prepared;
mod scan;

use prepared::{is_swift_file, PreparedRule};
use scan::scan;

pub use no_mistakes_rules_quality::swift_max_lines_per_file::RULE_ID;

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let normalized_root = crate::codebase::ts_resolver::normalize_path(root);
    let root = normalized_root.as_path();
    let mut roots = std::collections::BTreeSet::new();
    for rule in config.rule_applications(RULE_ID) {
        let opts = rule.try_rule_options()?;
        roots.extend(
            PreparedRule::new(&opts, root, &super::target_roots(root, config, rule))?.roots,
        );
    }
    let mut files: Vec<_> = roots
        .into_iter()
        .flat_map(|root| {
            discover_with_extensions(&root, &config.filesystem.skip_directories, &["swift"])
        })
        .collect();
    files.sort();
    files.dedup();
    check_with_files(root, config, &files)
}

super::diagnostic_source_rule_entrypoints!();

#[doc(hidden)]
pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let skip = super::skip_dir_set(config);
    let mut diagnostics = AnalysisDiagnostics::default();
    for rule in config.rule_applications(RULE_ID) {
        let opts = rule.try_rule_options()?;
        let mut prepared =
            PreparedRule::new(&opts, root, &super::target_roots(root, config, rule))?;
        prepared.allow.setup(root, config, rule, sources);
        let files: Vec<PathBuf> = all_files
            .iter()
            .filter(|path| {
                is_swift_file(path)
                    && super::file_allowed_by_roots_and_skip(root, &skip, path, &prepared.roots)
                    && !prepared.is_excluded(root, path)
            })
            .cloned()
            .collect();
        let files = super::path_filter::filter_rule_files(root, config, rule, &files)?;
        let mut findings = scan(root, &prepared, &files, sources);
        findings.extend(prepared.allow.finish(root, sources));
        diagnostics.append(super::file_diagnostics::application(
            root,
            sources,
            config,
            rule,
            findings,
            defer_suppression,
            super::file_diagnostics::InputUncertainty::ReadOrParse,
        )?);
    }
    Ok(super::file_diagnostics::sorted(diagnostics))
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
