use no_mistakes_rule_kernel::finding::RuleFinding;
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use globset::{Glob, GlobSet, GlobSetBuilder};
use rayon::prelude::*;
use serde::Deserialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

pub const RULE_ID: &str = "lockfile-allowlist";

const DEFAULT_ALLOWED: &[&str] = &["pnpm-lock.yaml"];
const DEFAULT_BANNED_BASENAMES: &[&str] = &[
    "package-lock.json",
    "npm-shrinkwrap.json",
    "yarn.lock",
    "bun.lock",
    "bun.lockb",
];

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) allowed: Vec<String>,
    pub(crate) banned_basenames: Vec<String>,
}

super::source_rule_entrypoints!(standalone);

pub(crate) fn check_with_files_and_sources(
    root: &Path,
    config: &NoMistakesConfig,
    all_files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
) -> Result<Vec<RuleFinding>> {
    super::selected_files::run_audited_rule_applications(
        root,
        config,
        all_files,
        sources,
        (RULE_ID, "allowed"),
        |opts: &Options| opts.allowed.len(),
        |opts, ctx| {
            let matchers = opts
                .allowed
                .iter()
                .map(|pattern| Glob::new(pattern).map(|glob| glob.compile_matcher()))
                .collect::<Result<Vec<_>, _>>()?;
            let mut findings = scan(root, opts, &ctx.files, opts.allowed.is_empty())?;
            findings.retain(|finding| {
                !ctx.audit.usage.suppress(
                    matchers
                        .iter()
                        .map(|matcher| matcher.is_match(&finding.file)),
                )
            });
            findings.extend(ctx.audit.finish_files(
                |index| ctx.scope.glob(&opts.allowed[index]),
                |index| opts.allowed[index].clone(),
                |index| opts.allowed[index].clone(),
            ));
            Ok(findings)
        },
    )
}

fn build_glob_set(patterns: &[&str]) -> Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    for pat in patterns {
        builder.add(Glob::new(pat)?);
    }
    Ok(builder.build()?)
}

fn scan(
    root: &Path,
    opts: &Options,
    files: &[PathBuf],
    apply_allow: bool,
) -> Result<Vec<RuleFinding>> {
    let banned: HashSet<&str> = if opts.banned_basenames.is_empty() {
        DEFAULT_BANNED_BASENAMES.iter().copied().collect()
    } else {
        opts.banned_basenames.iter().map(String::as_str).collect()
    };

    let allowed_patterns: Vec<&str> = if opts.allowed.is_empty() {
        DEFAULT_ALLOWED.to_vec()
    } else {
        opts.allowed.iter().map(String::as_str).collect()
    };

    let glob_set = build_glob_set(&allowed_patterns)?;

    let mut findings: Vec<RuleFinding> = files
        .par_iter()
        .flat_map(|path| {
            let basename = path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or_default();
            if !banned.contains(basename) {
                return Vec::new();
            }
            let rel = relative_slash_path(root, path);
            if apply_allow && glob_set.is_match(&rel) {
                return Vec::new();
            }
            vec![RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: rel.clone(),
                line: 1,
                message: format!(
                    "{rel}: lockfile is not allowed — remove it or add to the allowlist"
                ),
                import: None,
                target: None,
            }]
        })
        .collect();
    super::sort_findings::sort_by_file(&mut findings);
    Ok(findings)
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
mod tests;
