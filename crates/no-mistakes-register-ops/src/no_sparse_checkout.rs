use anyhow::Result;
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::rules as core_rules;
use no_mistakes_core::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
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
pub(crate) struct CompiledOptions {
    include: core_rules::path_filter::GlobMatcher,
}

pub fn validate_rule(rule: &RuleDef) -> Result<()> {
    compile_options(rule.strict_rule_options()?).map(drop)
}

#[doc(hidden)]
pub fn diagnostics_prepared(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    core_rules::source_access::collect_parallel_diagnostics(config, RULE_ID, |rule| {
        let opts = compile_options(rule.try_rule_options()?)?;
        let roots = core_rules::target_roots(root, config, rule);
        let skip = core_rules::skip_dir_set(config);
        let files: Vec<PathBuf> = all_files
            .iter()
            .filter(|path| core_rules::file_allowed_by_roots_and_skip(root, &skip, path, &roots))
            .filter(|path| {
                matches!(
                    path.extension().and_then(|value| value.to_str()),
                    Some("yml" | "yaml")
                )
            })
            .filter(|path| opts.include.is_match(&relative_slash_path(root, path)))
            .cloned()
            .collect();
        let files = core_rules::path_filter::filter_rule_files(root, config, rule, &files)?;
        let findings: Vec<RuleFinding> = files
            .par_iter()
            .flat_map(|path| scan::check_file(root, path, sources, session, defer_suppression))
            .collect();
        core_rules::file_diagnostics::application(
            root,
            sources,
            config,
            rule,
            findings,
            defer_suppression,
            core_rules::file_diagnostics::InputUncertainty::Read,
        )
    })
}
pub(crate) fn compile_options(options: Options) -> Result<CompiledOptions> {
    let include = if options.include.is_empty() {
        DEFAULT_INCLUDE
            .iter()
            .map(|value| (*value).to_string())
            .collect()
    } else {
        options.include
    };
    Ok(CompiledOptions {
        include: core_rules::path_filter::GlobMatcher::new(
            &include,
            &format!("{RULE_ID} options.include"),
        )?,
    })
}
#[cfg(test)]
mod tests;
