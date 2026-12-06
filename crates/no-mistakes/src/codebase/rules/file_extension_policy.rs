use no_mistakes_invocation::RepoPath;
use no_mistakes_rule_kernel::finding::RuleFinding;
use crate::codebase::ts_source::discover_files;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use rayon::prelude::*;
use serde::Deserialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

mod allow;
use allow::{audited, file_extension};

pub const RULE_ID: &str = "file-extension-policy";

#[derive(Deserialize, Default)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub(crate) struct ScopeSpec {
    pub(crate) path: String,
    pub(crate) banned_extensions: Vec<String>,
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) allowlist: Vec<String>,
    pub(crate) scopes: Vec<ScopeSpec>,
}

pub fn check(root: &Path, config: &NoMistakesConfig) -> Result<Vec<RuleFinding>> {
    let files = discover_files(root, &config.filesystem.skip_directories);
    let sources = super::source_access::complete_source_store_for_files(&files);
    check_with_files_and_sources(root, config, &files, &sources)
}

pub(crate) fn check_with_files(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
) -> Result<Vec<RuleFinding>> {
    let sources = super::source_store_for_files(all_files);
    check_with_files_and_sources(root, config, all_files, &sources)
}

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<Vec<RuleFinding>> {
    super::selected_files::run_parallel_rule_applications(config, RULE_ID, &|rule| {
        let opts: Options = rule.try_rule_options()?;
        let files =
            super::selected_rule_files_with_sources(root, config, rule, all_files, sources)?;
        let config_file = super::configured_root::config_file_for_rule(root, config, rule);
        let audit = super::allow_audit::AllowAudit::new_files(
            root,
            config,
            rule,
            Some(sources),
            "allowlist",
            opts.allowlist.len(),
        );
        let scope = super::allow_audit::CheckedScope::new(root, Some(sources), &files);
        let mut findings = scan(root, &opts, &files, &config_file, &audit);
        findings.extend(audit.finish_files(
            |index| {
                scope.exact(&opts.allowlist[index])
                    && RepoPath::parse(&opts.allowlist[index])
                        .is_ok_and(|entry| audited(&entry, &opts.scopes))
            },
            |index| {
                let file = &opts.allowlist[index];
                if RepoPath::from_root_or_relative(root, file)
                    .is_ok_and(|path| audited(&path, &opts.scopes))
                {
                    file.clone()
                } else {
                    String::new()
                }
            },
            |index| opts.allowlist[index].clone(),
        ));
        Ok(findings)
    })
}

fn scan(
    root: &Path,
    opts: &Options,
    files: &[PathBuf],
    config_file: &str,
    audit: &super::allow_audit::AllowAudit,
) -> Vec<RuleFinding> {
    let allowlist = HashSet::new();
    let mut findings = escaping_scope_findings(opts, config_file);
    // `par_iter` is a rayon iterator. Collect it before extending the Vec.
    let file_findings: Vec<RuleFinding> = files
        .par_iter()
        .flat_map(|path| check_file(path, root, &allowlist, &opts.scopes))
        .filter(|finding| {
            !audit
                .usage
                .suppress(opts.allowlist.iter().map(|entry| entry == &finding.file))
        })
        .collect();
    findings.extend(file_findings);
    super::sort_findings::sort_by_file(&mut findings);
    findings
}

fn escaping_scope_findings(opts: &Options, config_file: &str) -> Vec<RuleFinding> {
    opts.scopes
        .iter()
        .filter(|scope| parsed_scope_path(&scope.path).is_none())
        .map(|scope| {
            let display = RepoPath::slash_os_display(Path::new(&scope.path));
            RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: config_file.to_string(),
                line: 1,
                message: format!("{display}: configured root escapes the repository"),
                import: None,
                target: None,
            }
        })
        .collect()
}

pub(crate) fn check_file(
    path: &Path,
    root: &Path,
    allowlist: &HashSet<&str>,
    scopes: &[ScopeSpec],
) -> Vec<RuleFinding> {
    let Ok(rel) = RepoPath::from_os_path(root, path) else {
        return Vec::new();
    };
    let rel_str = rel.as_str();

    if allowlist.contains(rel_str) {
        return Vec::new();
    }

    // Skip TypeScript declaration files
    if is_typescript_declaration_file(rel_str) {
        return Vec::new();
    }

    let ext = file_extension(rel_str);

    for scope in scopes {
        // `./src` and `src/../src` are the same prefix as `src`. An escaping
        // scope is one config finding from `scan`, not a hit on each file.
        let Some(scope_path) = parsed_scope_path(&scope.path) else {
            continue;
        };
        if !scope_path.contains(&rel) {
            continue;
        }
        if scope
            .banned_extensions
            .iter()
            .any(|banned| banned.as_str() == ext)
        {
            return vec![RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: rel_str.to_string(),
                line: 1,
                message: format!("{rel_str}: file uses {ext} extension — align with scope policy"),
                import: None,
                target: None,
            }];
        }
    }
    Vec::new()
}

fn parsed_scope_path(path: &str) -> Option<RepoPath> {
    RepoPath::parse(path.trim_start_matches('/')).ok()
}

fn is_typescript_declaration_file(rel: &str) -> bool {
    rel.ends_with(".d.ts") || rel.ends_with(".d.mts") || rel.ends_with(".d.cts")
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
