use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use serde::Deserialize;
use std::path::{Path, PathBuf};

mod scan;

pub const RULE_ID: &str = "no-sparse-checkout";
const DEFAULT_INCLUDE: &[&str] = &[".github/workflows/**", ".github/actions/**"];
const FORBIDDEN_KEYS: &[&str] = &["sparse-checkout", "sparse-checkout-cone-mode"];

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) include: Vec<String>,
}
pub(in crate::codebase::rules) struct CompiledOptions {
    include: super::path_filter::GlobMatcher,
}

super::prepared_source_rule_entrypoints!(with_check);

#[doc(hidden)]
pub fn diagnostics_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    super::source_access::collect_parallel_diagnostics(config, RULE_ID, |rule| {
        let opts = compile_options(rule.try_rule_options()?)?;
        let roots = super::target_roots(root, config, rule);
        let skip = super::skip_dir_set(config);
        let files: Vec<PathBuf> = all_files
            .iter()
            .filter(|path| super::file_allowed_by_roots_and_skip(root, &skip, path, &roots))
            .filter(|path| {
                matches!(
                    path.extension().and_then(|value| value.to_str()),
                    Some("yml" | "yaml")
                )
            })
            .filter(|path| opts.include.is_match(&relative_slash_path(root, path)))
            .cloned()
            .collect();
        let files = super::path_filter::filter_rule_files(root, config, rule, &files)?;
        let findings: Vec<RuleFinding> = files
            .par_iter()
            .flat_map(|path| scan::check_file(root, path, sources, session, defer_suppression))
            .collect();
        super::file_diagnostics::application(
            root,
            sources,
            config,
            rule,
            findings,
            defer_suppression,
            super::file_diagnostics::InputUncertainty::Read,
        )
    })
}
pub(in crate::codebase::rules) fn compile_options(options: Options) -> Result<CompiledOptions> {
    let include = if options.include.is_empty() {
        DEFAULT_INCLUDE
            .iter()
            .map(|value| (*value).to_string())
            .collect()
    } else {
        options.include
    };
    Ok(CompiledOptions {
        include: super::path_filter::GlobMatcher::new(
            &include,
            &format!("{RULE_ID} options.include"),
        )?,
    })
}
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
