use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::source_access::RuleSources;
use no_mistakes_rules_quality::config_path_references::check_keys;
pub(crate) use no_mistakes_rules_quality::config_path_references::Options;
pub use no_mistakes_rules_quality::config_path_references::RULE_ID;
use rayon::prelude::*;
use std::path::{Path, PathBuf};
mod presets;
super::diagnostic_source_rule_entrypoints!(true);

/// A selector that cannot be judged follows `options.unanalyzable`.
#[doc(hidden)]
pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let batches: Result<Vec<_>> = config
        .rule_applications(RULE_ID)
        .into_par_iter()
        .map(|rule| {
            let policy = config.effective_rule_analysis(rule)?.unanalyzable;
            let mut report = evaluate_rule(root, config, rule, all_files, sources)?;
            if !defer_suppression {
                for findings in [&mut report.findings, &mut report.unread] {
                    super::suppress_rule_findings_with_sources(root, findings, sources);
                }
            }
            let mut diagnostics = AnalysisDiagnostics {
                findings: report.findings,
                ..Default::default()
            };
            for finding in report.unread {
                diagnostics.unanalyzable(policy, finding);
            }
            Ok(diagnostics)
        })
        .collect();
    let mut diagnostics = AnalysisDiagnostics::default();
    for batch in batches? {
        diagnostics.append(batch);
    }
    super::sort_findings(&mut diagnostics.findings);
    super::sort_findings(&mut diagnostics.advisories);
    Ok(diagnostics)
}

#[derive(Default)]
struct Report {
    findings: Vec<RuleFinding>,
    /// What cannot be judged.
    unread: Vec<RuleFinding>,
}

fn evaluate_rule(
    root: &Path,
    config: &NoMistakesConfig,
    rule: &crate::config::v2::schema::RuleDef,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<Report> {
    let opts: Options = rule.try_rule_options()?;
    opts.validate()?;
    let target_roots = super::target_roots(root, config, rule);
    let skip = super::skip_dir_set(config);
    let config_universe: Vec<PathBuf> = all_files
        .iter()
        .filter(|p| super::file_allowed_by_roots_and_skip(root, &skip, p, &target_roots))
        .cloned()
        .collect();
    let config_files = super::path_filter::filter_rule_files(root, config, rule, &config_universe)?;
    let reference_candidates = existence_candidates(all_files, &target_roots);
    scan(
        root,
        config,
        &opts,
        &config_files,
        &reference_candidates,
        &target_roots,
        sources,
    )
}

fn existence_candidates(all_files: &[PathBuf], target_roots: &[PathBuf]) -> Vec<PathBuf> {
    all_files
        .iter()
        .filter(|path| {
            target_roots
                .iter()
                .any(|rule_root| path.starts_with(rule_root))
        })
        .cloned()
        .collect()
}

fn scan(
    root: &Path,
    config: &NoMistakesConfig,
    opts: &Options,
    config_candidates: &[PathBuf],
    reference_candidates: &[PathBuf],
    target_roots: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<Report> {
    let config_files = super::matching_files(root, &opts.files, config_candidates, target_roots)?;
    let preset_candidates = if opts.files.is_empty() {
        config_candidates
    } else {
        &config_files
    };
    let rel_files = reference_candidates
        .iter()
        .map(|path| relative_slash_path(root, path))
        .collect::<Vec<_>>();
    let mut report = Report::default();
    for path in &config_files {
        let rel = relative_slash_path(root, path);
        let Some(source) = super::read_language_source(sources, path) else {
            continue;
        };
        let value = match crate::codebase::structured_value::parse_structured_value(path, &source) {
            Ok(value) => value,
            Err(error) => {
                report.findings.push(parse_finding(&rel, error));
                continue;
            }
        };
        let located = (&value, &|key: &_| {
            sources.key_line(path, key) as Option<usize>
        });
        check_keys(
            root,
            path,
            &rel,
            opts,
            (located.0, located.1),
            &rel_files,
            &mut report.findings,
        )?;
    }
    presets::scan(
        root,
        config,
        opts,
        preset_candidates,
        &rel_files,
        sources,
        &mut report,
    )?;
    super::sort_findings::sort_by_file_and_message(&mut report.findings);
    Ok(report)
}

fn parse_finding(rel: &str, error: String) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: rel.to_string(),
        line: 1,
        message: format!("{rel}: {error}"),
        import: None,
        target: None,
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
