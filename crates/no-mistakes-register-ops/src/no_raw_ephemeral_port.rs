use anyhow::Result;
use no_mistakes_actions_engine::file_matching::FileMatcher;
use no_mistakes_core::codebase::rules::{self as core_rules, masked_source::FileAllow};
use no_mistakes_core::codebase::ts_source::SourceStore;
use no_mistakes_core::config::v2::{schema::RuleDef, NoMistakesConfig};
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use no_mistakes_rule_kernel::finding::RuleFinding;
use rayon::prelude::*;
use serde::Deserialize;
use std::path::{Path, PathBuf};

mod ast;
mod bindings;
mod python;
mod scan;

pub const RULE_ID: &str = "no-raw-ephemeral-port";

pub(super) const DEFAULT_MESSAGE: &str =
    "raw ephemeral port 0 bind/listen can occupy a deterministic runner slice. Pass the port assigned by your runner or allocator.";

const DEFAULT_INCLUDE: &[&str] = &[
    "**/*.bash",
    "**/*.cjs",
    "**/*.cs",
    "**/*.cts",
    "**/*.js",
    "**/*.jsx",
    "**/*.mjs",
    "**/*.mts",
    "**/*.py",
    "**/*.rs",
    "**/*.sh",
    "**/*.swift",
    "**/*.ts",
    "**/*.tsx",
    "**/*.yaml",
    "**/*.yml",
    "**/*.zsh",
];

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) include: Vec<String>,
    pub(crate) allow: Vec<String>,
    pub(crate) message: Option<String>,
}

pub(crate) struct CompiledOptions {
    include: Vec<String>,
    allow: FileAllow,
    bind: regex::Regex,
    message: String,
}

pub fn validate_rule(rule: &RuleDef) -> Result<()> {
    compile_options(rule.strict_rule_options()?).map(drop)
}

#[doc(hidden)]
pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut diagnostics = AnalysisDiagnostics::default();
    for rule in config.rule_applications(RULE_ID) {
        let mut opts = compile_options(rule.try_rule_options()?)?;
        opts.allow.setup(root, config, rule, sources);
        let (files, target_roots) = core_rules::selected_rule_files_with_roots_and_sources(
            root, config, rule, all_files, sources,
        )?;
        if files.is_empty() {
            if opts.allow.audits_missing_files() {
                if let Ok(matcher) =
                    FileMatcher::new(root, &target_roots, opts.include.iter().map(String::as_str))
                {
                    diagnostics
                        .findings
                        .extend(opts.allow.finish_missing_selected(|file| {
                            matcher.is_match(
                                &no_mistakes_core::codebase::ts_resolver::normalize_path(
                                    &no_mistakes_core::config::resolve(root, Path::new(file)),
                                ),
                            )
                        }));
                }
            }
            continue;
        }
        let matcher =
            FileMatcher::new(root, &target_roots, opts.include.iter().map(String::as_str))?;
        let files = matcher.select(&files);
        let mut findings = scan_files(root, &opts, &files, sources, defer_suppression);
        findings.extend(opts.allow.finish_selected(root, sources, |file| {
            matcher.is_match(&no_mistakes_core::codebase::ts_resolver::normalize_path(
                &no_mistakes_core::config::resolve(root, Path::new(file)),
            ))
        }));
        diagnostics.append(core_rules::file_diagnostics::application(
            root,
            sources,
            config,
            rule,
            findings,
            defer_suppression,
            core_rules::file_diagnostics::InputUncertainty::ReadOrParse,
        )?);
    }
    Ok(core_rules::file_diagnostics::sorted(diagnostics))
}

pub(crate) fn compile_options(opts: Options) -> Result<CompiledOptions> {
    let include = if opts.include.is_empty() {
        DEFAULT_INCLUDE
            .iter()
            .map(|pattern| (*pattern).to_string())
            .collect()
    } else {
        opts.include
    };
    Ok(CompiledOptions {
        include,
        allow: FileAllow::new(&opts.allow, &format!("{RULE_ID} allow"))?,
        bind: regex::Regex::new(python::BIND_PATTERN).expect("bind pattern"),
        message: match opts.message.filter(|hint| !hint.is_empty()) {
            Some(hint) => format!("{DEFAULT_MESSAGE} {hint}"),
            None => DEFAULT_MESSAGE.to_string(),
        },
    })
}

fn scan_files(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Vec<RuleFinding> {
    files
        .par_iter()
        .flat_map(|path| scan::check_file(root, path, opts, sources, defer_suppression))
        .collect()
}

#[cfg(test)]
mod tests;
