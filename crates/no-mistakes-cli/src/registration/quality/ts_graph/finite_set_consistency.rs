use anyhow::Result;
use no_mistakes_core::codebase::dependencies::graph::TsFactLookup;
use no_mistakes_core::codebase::rules::path_filter::filter_rule_files;
use no_mistakes_core::codebase::rules::{
    file_allowed_by_roots_and_skip, skip_dir_set, target_roots,
};
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::sort_findings;
use no_mistakes_rule_kernel::finite_set::{Options, RULE_ID};
use no_mistakes_rule_kernel::suppression::suppress_rule_findings_with_sources;
use no_mistakes_rules_quality::finite_set_consistency::{
    extract::PATH_REGEX_CAPTURE, scan, ScanInput,
};
use rayon::prelude::*;
use std::path::{Path, PathBuf};

mod path_entries;
pub(crate) mod prepared;
use path_entries::path_regex_capture_files;
use prepared::PreparedInputs;

pub(crate) fn diagnostics_with_lookup(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    facts: Option<&dyn TsFactLookup>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let observer = no_mistakes_core::diagnostics::current();
    let all: Result<Vec<_>> = config
        .rule_applications(RULE_ID)
        .into_par_iter()
        .map(|rule| {
            no_mistakes_core::diagnostics::with_observer(observer.clone(), || {
                let opts: Options = rule.try_rule_options()?;
                opts.validate()?;
                let policy = config.effective_rule_analysis(rule)?;
                opts.validate_kinds(policy.effort)?;
                let target_roots = target_roots(root, config, rule);
                let skip = skip_dir_set(config);
                let files: Vec<PathBuf> = all_files
                    .iter()
                    .filter(|p| file_allowed_by_roots_and_skip(root, &skip, p, &target_roots))
                    .cloned()
                    .collect();
                let files = filter_rule_files(root, config, rule, &files)?;
                let path_files = if opts.sets.iter().any(|spec| spec.kind == PATH_REGEX_CAPTURE) {
                    path_regex_capture_files(
                        root,
                        config,
                        rule,
                        sources,
                        &skip,
                        &target_roots,
                        &files,
                    )?
                } else {
                    Vec::new()
                };
                scan(ScanInput {
                    root,
                    policy,
                    opts: &opts,
                    files: &files,
                    target_roots: &target_roots,
                    inputs: &PreparedInputs { sources, facts },
                    path_files: &path_files,
                })
            })
        })
        .collect();
    let mut output = AnalysisDiagnostics::default();
    for chunk in all? {
        output.append(chunk);
    }
    if !defer_suppression {
        suppress_rule_findings_with_sources(root, &mut output.findings, sources);
        suppress_rule_findings_with_sources(root, &mut output.advisories, sources);
    }
    sort_findings(&mut output.findings);
    sort_findings(&mut output.advisories);
    Ok(output)
}
