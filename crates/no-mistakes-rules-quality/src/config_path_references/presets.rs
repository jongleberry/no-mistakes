use super::references::{folder_glob_exists, reference_exists};
use super::{missing_finding, KeyLine, Options, RULE_ID};
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;
mod extract;
mod oxlint;
mod pnpm;
#[cfg(test)]
mod pnpm_dynamic_tests;
#[cfg(test)]
mod tests;
mod types;
mod unread;
pub use extract::{extract, is_supported_preset, matches_preset};
pub use pnpm::{workspace_filters, WorkspaceFilter};
pub use types::{Extracted, PathMatch};
pub use unread::push_filter;
pub fn push_missing(
    root: &Path,
    path: &Path,
    rel: &str,
    rel_files: &[String],
    (findings, key_line): (&mut Vec<RuleFinding>, KeyLine<'_>),
    extracted: Extracted,
) -> Result<()> {
    if !exists(root, path, rel_files, &extracted)? {
        let key = extracted.label.unwrap_or_else(|| extracted.at.to_string());
        let line = key_line(&extracted.at).unwrap_or(1);
        findings.push(missing_finding((rel, line), &extracted.value, &key));
    }
    Ok(())
}

fn finding(rel: &str, line: usize, message: String, target: String) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: rel.to_string(),
        line,
        message,
        import: None,
        target: Some(target),
    }
}

fn exists(root: &Path, path: &Path, rel_files: &[String], extracted: &Extracted) -> Result<bool> {
    let opts = Options {
        allow_globs: matches!(
            extracted.matching,
            PathMatch::PathOrGlob | PathMatch::FolderGlob | PathMatch::Glob(_)
        ),
        base_dir: extracted.base_dir,
        ..Default::default()
    };
    match &extracted.matching {
        PathMatch::RepositoryFileGlob => {
            let matcher =
                no_mistakes_rule_kernel::validate_options::repository_glob(&extracted.value)?
                    .compile_matcher();
            Ok(rel_files.iter().any(|rel| matcher.is_match(rel)))
        }
        PathMatch::FolderGlob => folder_glob_exists(root, path, &opts, &extracted.value, rel_files),
        PathMatch::Glob(glob) => reference_exists(root, path, &opts, glob, rel_files),
        PathMatch::Path | PathMatch::PathOrGlob => {
            reference_exists(root, path, &opts, &extracted.value, rel_files)
        }
    }
}
