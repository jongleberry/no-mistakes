use super::file_diagnostics::run_rule_applications;
use super::file_matching::{configured_includes, matching_files};
use super::host::{ActionsRuleHost, FileSelection, SelectedRuleFiles};
use crate::composite_step_schema::{
    check_source, compile_options, CompiledOptions as InnerCompiledOptions, Options,
    DEFAULT_INCLUDE, RULE_ID,
};
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::source_access::read_language_source;
use rayon::prelude::*;
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

struct CompiledOptions {
    defer_suppression: bool,
    include: Vec<String>,
    inner: InnerCompiledOptions,
}

pub fn check_with_files_and_sources_deferred(
    host: &impl ActionsRuleHost,
    all_files: &[PathBuf],
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    let root = host.root();
    run_rule_applications(host, RULE_ID, |rule| {
        let mut raw: Options = rule.try_rule_options()?;
        let include = configured_includes(std::mem::take(&mut raw.include), DEFAULT_INCLUDE);
        let compiled = CompiledOptions {
            defer_suppression,
            include,
            inner: compile_options(raw),
        };
        let SelectedRuleFiles {
            files,
            roots: target_roots,
        } = host.select_rule_files(rule, all_files, FileSelection::default())?;
        if files.is_empty() {
            return Ok(Vec::new());
        }
        let files = matching_files(root, &compiled.include, &files, &target_roots)?;
        Ok(scan_files(host, &compiled, &files))
    })
}

fn scan_files(
    host: &impl ActionsRuleHost,
    opts: &CompiledOptions,
    files: &[PathBuf],
) -> Vec<RuleFinding> {
    host.trace("github-actions-composite-step-schema.scan-files", || {
        files
            .par_iter()
            .flat_map(|path| check_file(host, path, opts))
            .collect()
    })
}

fn check_file(
    host: &impl ActionsRuleHost,
    path: &Path,
    opts: &CompiledOptions,
) -> Vec<RuleFinding> {
    host.trace("github-actions-composite-step-schema.scan", || {
        let rel = relative_slash_path(host.root(), path);
        let Some(source) = read_language_source(host, path) else {
            return Vec::new();
        };
        if !opts.defer_suppression && host.has_disable_file_comment(&source, RULE_ID) {
            return Vec::new();
        }
        let mut findings = check_source(&rel, &source, &opts.inner);
        if !opts.defer_suppression {
            host.suppress_for_path(path, &mut findings);
        }
        findings
    })
}
