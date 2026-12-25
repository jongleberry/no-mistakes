use super::allow_audit::ExceptionAudit;
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::{Context, Result};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use regex::Regex;
use serde::Deserialize;
use std::cell::Cell;
use std::path::{Path, PathBuf};

mod scan;
use scan::scan_sha_lines;

thread_local! {
    pub(super) static PREFILTER_SKIPS: Cell<u32> = const { Cell::new(0) };
}

pub const RULE_ID: &str = "no-test-git-sha";

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    /// Regexes whose matching literal is an intentional generated/ref-shape assertion.
    pub(crate) allowed_contexts: Vec<String>,
}

pub(in crate::codebase::rules) struct CompiledOptions {
    contexts: Vec<Regex>,
    audit: Option<ExceptionAudit>,
    sha: Regex,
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
        let raw: Options = rule.try_rule_options()?;
        let audit = ExceptionAudit::new(
            root,
            config,
            rule,
            sources,
            "allowedContexts",
            &raw.allowed_contexts,
        );
        let mut options = compile_options(raw)?;
        options.audit = Some(audit);
        let target_roots = super::target_roots(root, config, rule);
        let skip = super::skip_dir_set(config);
        let candidates: Vec<PathBuf> = all_files
            .iter()
            .filter(|path| super::file_allowed_by_roots_and_skip(root, &skip, path, &target_roots))
            .cloned()
            .collect();
        let candidates = super::path_filter::filter_rule_files(root, config, rule, &candidates)?;
        let mut findings: Vec<_> = candidates
            .par_iter()
            .flat_map(|path| check_file(root, path, &options, sources, session))
            .collect();
        findings.extend(options.audit.as_ref().unwrap().finish(sources, |_| true));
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
    let contexts = options
        .allowed_contexts
        .iter()
        .map(|pattern| {
            Regex::new(pattern)
                .with_context(|| format!("{RULE_ID} options.allowedContexts regex `{pattern}`"))
        })
        .collect::<Result<_>>()?;
    Ok(CompiledOptions {
        contexts,
        audit: None,
        sha: Regex::new(r"(?i)[0-9a-f]{40}").expect("SHA regex"),
    })
}

fn check_file(
    root: &Path,
    path: &Path,
    options: &CompiledOptions,
    sources: &SourceStore,
    session: Option<&AnalysisSession>,
) -> Vec<RuleFinding> {
    let content = match super::source_access::read_selected_source(
        root, path, RULE_ID, sources, session,
    ) {
        Ok(content) => content,
        Err(finding) => return vec![*finding],
    };
    if let Some(audit) = &options.audit {
        audit.checked(path);
    }
    if !super::byte_prefilter::contains_hex_run(content.as_bytes(), 40) {
        PREFILTER_SKIPS.with(|skips| skips.set(skips.get() + 1));
        return Vec::new();
    }
    scan_sha_lines(root, path, &content, options)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
