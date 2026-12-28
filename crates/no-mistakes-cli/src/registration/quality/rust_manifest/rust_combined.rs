use anyhow::Result;
use no_mistakes_core::codebase::rules::file_diagnostics;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
pub(crate) use no_mistakes_rules_quality::rust_source::{
    MAX_LINES_PER_FILE as RUST_MAX_LINES_PER_FILE, NO_INLINE_ALLOWS as RUST_NO_INLINE_ALLOWS,
    NO_INLINE_TESTS as RUST_NO_INLINE_TESTS,
};
use rayon::prelude::*;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(crate) mod scan;
pub(crate) mod selection;
pub(crate) mod standalone;
use selection::{add_inline_allows_work, add_inline_tests_work, add_max_lines_work};

pub(crate) const DEFAULT_SRC_MAX: usize = 200;
pub(crate) const DEFAULT_TEST_MAX: usize = 500;

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) src_max: Option<usize>,
    pub(crate) test_max: Option<usize>,
    pub(crate) excludes: Vec<String>,
    pub(crate) roots: Option<Vec<PathBuf>>,
}

pub(crate) fn is_test_file(root: &Path, path: &Path) -> bool {
    let rel = relative_slash_path(root, path);
    rel.contains("/tests/")
        || rel.starts_with("tests/")
        || path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n == "tests.rs")
}

#[derive(Default)]
pub(crate) struct RustWork<'a> {
    pub(crate) applications: Vec<(&'a RuleDef, Option<usize>)>,
    pub(crate) max_limits: Vec<usize>,
    pub(crate) inline_tests: bool,
    pub(crate) inline_allows: bool,
}

pub(crate) fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    diagnostics_with_parser(
        root,
        config,
        all_files,
        sources,
        defer_suppression,
        &syn::parse_file,
    )
}

pub(crate) fn diagnostics_with_parser(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
    parse: &(dyn Fn(&str) -> syn::Result<syn::File> + Sync),
) -> Result<AnalysisDiagnostics> {
    let mut work = BTreeMap::<PathBuf, RustWork>::new();
    add_max_lines_work(root, config, all_files, &mut work)?;
    add_inline_tests_work(root, config, all_files, &mut work)?;
    add_inline_allows_work(root, config, all_files, &mut work)?;

    let outputs: Result<Vec<_>> = work
        .par_iter()
        .map(|(path, work)| {
            let findings =
                scan::scan_file_outputs(root, path, work, sources, defer_suppression, parse);
            let mut diagnostics = AnalysisDiagnostics::default();
            for (rule, limit) in &work.applications {
                let selected = findings
                    .iter()
                    .filter(|(candidate_limit, finding)| {
                        finding.rule == rule.rule && candidate_limit == limit
                    })
                    .map(|(_, finding)| finding.clone())
                    .collect();
                diagnostics.append(file_diagnostics::route_application(
                    config,
                    rule,
                    selected,
                    |_| true,
                )?);
            }
            Ok(diagnostics)
        })
        .collect();
    let mut diagnostics = AnalysisDiagnostics::default();
    for output in outputs? {
        diagnostics.append(output);
    }
    Ok(file_diagnostics::sorted(diagnostics))
}
