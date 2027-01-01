mod compile;
mod patterns;
mod runtime_patterns;
mod scan;

use anyhow::Result;
use compile::{compile_builtin, compile_pattern};
use no_mistakes_rule_kernel::finding::{sort_findings, RuleFinding};
use no_mistakes_rule_kernel::path_filter::GlobMatcher;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::source_access::{read_failure, RuleSources};
use patterns::DEFAULT_PATTERNS;
use rayon::prelude::*;
use regex::Regex;
use scan::check_source;
use serde::Deserialize;
use std::path::{Path, PathBuf};

pub use no_mistakes_testing_engine::ids::TEST_NO_DEPENDENCY_PINS as RULE_ID;

/// the supported test-file pattern.
const DEFAULT_INCLUDE_RE: &str =
    r"(?:^|/)(?:__tests__/.*|[^/]+(?:\.mock)?\.test\.(?:mts|ts|tsx|mjs|js|cts|cjs))$";

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub struct Options {
    pub include: Vec<String>,
    pub patterns: Vec<PatternOption>,
}

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct PatternOption {
    pub reason: String,
    pub regex: String,
}

pub(super) struct CompiledPattern {
    reason: String,
    regex: Regex,
    reject_preceding_at: bool,
    multiline: bool,
    /// Default patterns report their `pin` capture, skip placeholder values,
    /// and honor `line_context`; custom patterns report every match.
    builtin: bool,
    line_context: Option<Regex>,
}

pub struct CompiledOptions {
    include: GlobMatcher,
    default_include: Regex,
    patterns: Vec<CompiledPattern>,
}

impl CompiledOptions {
    fn includes(&self, rel: &str) -> bool {
        if self.include.is_empty() {
            self.default_include.is_match(rel)
        } else {
            self.include.is_match(rel)
        }
    }
}

pub fn scan_with_sources<S: RuleSources + Sync>(
    root: &Path,
    opts: &Options,
    files: &[PathBuf],
    sources: &S,
) -> Result<Vec<RuleFinding>> {
    let Some(compiled) = compile_for_scan(root, opts, files)? else {
        return Ok(Vec::new());
    };
    let mut findings: Vec<RuleFinding> = files
        .par_iter()
        .flat_map(|path| check_file_with_sources(root, path, &compiled, sources))
        .collect();
    sort_findings(&mut findings);
    Ok(findings)
}

/// File queries validate user input too, but only a scan needs the built-in regexes.
pub fn validate_options(opts: &Options) -> Result<()> {
    compile_include(opts)?;
    compile_custom_patterns(opts)?;
    Ok(())
}

fn compile_include(opts: &Options) -> Result<GlobMatcher> {
    GlobMatcher::new(&opts.include, &format!("{RULE_ID} include"))
}

fn compile_custom_patterns(opts: &Options) -> Result<Vec<CompiledPattern>> {
    opts.patterns
        .iter()
        .map(|pattern| compile_pattern(&pattern.reason, &pattern.regex, false))
        .collect()
}

fn compile_for_scan(
    root: &Path,
    opts: &Options,
    files: &[PathBuf],
) -> Result<Option<CompiledOptions>> {
    let default_include = default_include_regex();
    // Partial checks often select only production files. Custom globs and patterns
    // must still be validated even when the selection is empty.
    if opts.include.is_empty()
        && opts.patterns.is_empty()
        && !files
            .iter()
            .any(|path| default_include.is_match(&relative_slash_path(root, path)))
    {
        return Ok(None);
    }
    compile_with_include(opts, default_include).map(Some)
}

pub fn compile_options(opts: &Options) -> Result<CompiledOptions> {
    compile_with_include(opts, default_include_regex())
}

fn compile_with_include(opts: &Options, default_include: Regex) -> Result<CompiledOptions> {
    let include = compile_include(opts)?;
    let patterns = if opts.patterns.is_empty() {
        let dependency = DEFAULT_PATTERNS
            .iter()
            .map(|(reason, regex, multiline)| compile_builtin(reason, regex, *multiline, None));
        let runtime = runtime_patterns::all()
            .iter()
            .map(|(reason, regex, context)| compile_builtin(reason, regex, false, *context));
        dependency.chain(runtime).collect::<Result<Vec<_>>>()?
    } else {
        compile_custom_patterns(opts)?
    };
    Ok(CompiledOptions {
        include,
        default_include,
        patterns,
    })
}

fn default_include_regex() -> Regex {
    Regex::new(DEFAULT_INCLUDE_RE).expect("default test-file include regex is valid")
}

fn check_file_with_sources<S: RuleSources>(
    root: &Path,
    path: &Path,
    opts: &CompiledOptions,
    sources: &S,
) -> Vec<RuleFinding> {
    let rel = relative_slash_path(root, path);
    if !opts.includes(&rel) {
        return Vec::new();
    }
    match sources.read_source_path(path) {
        Ok(content) => check_source(&rel, &content, opts),
        Err(error) => vec![read_failure(root, path, RULE_ID, &error)],
    }
}

#[cfg(test)]
mod tests;
