use super::masked_source::FileAllow;
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use no_mistakes_rule_kernel::file_diagnostics::AnalysisDiagnostics;
use serde::Deserialize;
use std::path::{Path, PathBuf};

mod scan;

pub const RULE_ID: &str = "csharp-no-async-void-delegate";

pub(super) const DEFAULT_MESSAGE: &str =
    "do not pass an async lambda to a void Action API; wrap as () => _ = FooAsync()";

const DEFAULT_CONSTRUCTORS: &[&str] = &["Command"];
const DEFAULT_METHODS: &[&str] = &["BeginInvokeOnMainThread"];

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) constructors: Vec<String>,
    pub(crate) methods: Vec<String>,
    pub(crate) allow: Vec<String>,
    pub(crate) message: Option<String>,
}

pub(in crate::codebase::rules) struct CompiledOptions {
    pub(super) constructors: Vec<String>,
    pub(super) methods: Vec<String>,
    pub(super) allow: FileAllow,
    pub(super) message: String,
}

super::borrowed_source_rule_entrypoints!();

pub(crate) fn check_with_files_sources_and_deferred_suppression(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<Vec<super::RuleFinding>> {
    diagnostics_with_files_and_sources(root, config, all_files, sources, defer_suppression)
        .map(|output| output.findings)
}

/// A file that cannot be read may hold a delegate, so `unanalyzable` decides it.
#[doc(hidden)]
pub fn diagnostics_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &SourceStore,
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let mut output = AnalysisDiagnostics::default();
    for rule in config.rule_applications(RULE_ID) {
        let mut opts = compile_options(rule.try_rule_options()?)?;
        opts.allow.setup(root, config, rule, sources);
        let policy = config.effective_rule_analysis(rule)?.unanalyzable;
        let files = super::selected_rule_files_matching_with_sources(
            root, config, rule, all_files, sources, is_csharp_file,
        )?;
        for finding in super::scan_masked_files(
            root,
            &opts,
            &files,
            sources,
            defer_suppression,
            scan::check_file,
        ) {
            if finding.target.as_deref() == Some("unanalyzable") {
                output.unanalyzable(policy, finding);
            } else {
                output.findings.push(finding);
            }
        }
        for path in &files {
            let Err(error) = sources.read_source_path(path) else {
                continue;
            };
            let relative = crate::codebase::ts_source::relative_slash_path(root, path);
            // A tracked file deleted from the worktree holds nothing to check.
            if error.kind() == std::io::ErrorKind::NotFound || opts.allow.is_match(&relative) {
                continue;
            }
            output.unanalyzable(
                policy,
                super::source_access::read_failure(root, path, RULE_ID, &error),
            );
        }
        output.findings.extend(opts.allow.finish(root, sources));
    }
    Ok(super::file_diagnostics::sorted(output))
}

pub(in crate::codebase::rules) fn compile_options(opts: Options) -> Result<CompiledOptions> {
    Ok(CompiledOptions {
        constructors: names(opts.constructors, DEFAULT_CONSTRUCTORS),
        methods: names(opts.methods, DEFAULT_METHODS),
        allow: FileAllow::new(&opts.allow, &format!("{RULE_ID} allow"))?,
        message: match opts.message.filter(|hint| !hint.is_empty()) {
            Some(hint) => format!("{DEFAULT_MESSAGE} {hint}"),
            None => DEFAULT_MESSAGE.to_string(),
        },
    })
}

fn names(mut configured: Vec<String>, defaults: &[&str]) -> Vec<String> {
    if configured.is_empty() {
        return defaults.iter().map(|name| (*name).to_owned()).collect();
    }
    configured.retain(|name| !name.is_empty());
    configured
}

fn is_csharp_file(path: &Path) -> bool {
    path.extension().and_then(|ext| ext.to_str()) == Some("cs")
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
