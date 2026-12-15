use super::file_diagnostics::{application, sorted};
use super::host::{ActionsRuleHost, FileSelection};
use crate::pinned_hash::{
    build_exclude_globset, build_patterns, check_malformed_yaml, check_parsed_yaml, Options,
    ParsedYamlCheck, RULE_ID,
};
use anyhow::Result;
use globset::GlobSet;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, InputUncertainty};
use no_mistakes_rule_kernel::finding::RuleFinding;
use no_mistakes_rule_kernel::paths::relative_slash_path;
use no_mistakes_rule_kernel::source_access::checked_source;
use rayon::prelude::*;
use regex::Regex;
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

pub fn diagnostics_with_files_and_sources(
    host: &impl ActionsRuleHost,
    files: &[PathBuf],
    defer_suppression: bool,
) -> Result<AnalysisDiagnostics> {
    let outputs: Result<Vec<_>> = host
        .rule_applications(RULE_ID)
        .into_par_iter()
        .map(|rule| {
            let opts: Options = rule.try_rule_options()?;
            let selected = host
                .select_rule_files(rule, files, FileSelection::default())?
                .files;
            let findings = scan(host, &opts, &selected);
            application(
                host,
                rule,
                findings,
                defer_suppression,
                InputUncertainty::ReadOrParse,
            )
        })
        .collect();
    let mut diagnostics = AnalysisDiagnostics::default();
    for output in outputs? {
        diagnostics.append(output);
    }
    Ok(sorted(diagnostics))
}

pub fn check_with_files_sources_and_deferred_suppression(
    host: &impl ActionsRuleHost,
    files: &[PathBuf],
    defer_suppression: bool,
) -> Result<Vec<RuleFinding>> {
    diagnostics_with_files_and_sources(host, files, defer_suppression).map(|output| output.findings)
}

fn scan(host: &impl ActionsRuleHost, opts: &Options, files: &[PathBuf]) -> Vec<RuleFinding> {
    let exclude_set = build_exclude_globset(&opts.exclude_paths);
    let (uses_re, sha_re, version_re) = build_patterns();
    files
        .par_iter()
        .flat_map(|path| {
            check_file_with_sources(
                host,
                path,
                &exclude_set,
                (&uses_re, &sha_re, &version_re),
                opts.images,
            )
        })
        .collect()
}

fn check_file_with_sources(
    host: &impl ActionsRuleHost,
    path: &Path,
    exclude_set: &GlobSet,
    patterns: (&Regex, &Regex, &Regex),
    images: bool,
) -> Vec<RuleFinding> {
    let root = host.root();
    let rel = relative_slash_path(root, path);
    if exclude_set.is_match(rel.as_str()) {
        return Vec::new();
    }
    let ext = path.extension().and_then(|extension| extension.to_str());
    if !matches!(ext, Some("yml" | "yaml"))
        || (!rel.starts_with(".github/workflows/")
            && !(rel.starts_with(".github/actions/")
                && (rel.ends_with("/action.yml") || rel.ends_with("/action.yaml"))))
    {
        return Vec::new();
    }
    let content = match checked_source(host, path, root, RULE_ID) {
        Ok(source) => source,
        Err(finding) => return vec![*finding],
    };
    check_source(host, path, &rel, patterns, images, &content)
}

fn check_source(
    host: &impl ActionsRuleHost,
    path: &Path,
    file: &str,
    patterns: (&Regex, &Regex, &Regex),
    images: bool,
    content: &str,
) -> Vec<RuleFinding> {
    let root = host.root();
    match host.parse_yaml_documents_path(path) {
        Ok(()) => {
            let positional = host.positional_yaml(path, content);
            check_parsed_yaml(ParsedYamlCheck {
                path,
                root,
                file,
                doc: &positional.document,
                incomplete_line: positional.incomplete_line,
                recovery: positional.recovery.as_ref(),
                content,
                patterns,
                images,
            })
        }
        Err(error) => check_malformed_yaml(path, root, file, content, patterns, &error),
    }
}
