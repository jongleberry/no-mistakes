use super::references::reference_exists;
use super::{Options, RULE_ID};
use anyhow::Result;
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::Path;
mod extract;
mod oxlint;
mod pnpm;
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
    findings: &mut Vec<RuleFinding>,
    extracted: Extracted,
) -> Result<()> {
    if !exists(root, path, rel_files, &extracted)? {
        let message = format!(
            "{rel}: config path `{}` from `{}` does not exist",
            extracted.value, extracted.field
        );
        findings.push(finding(rel, message, extracted.value));
    }
    Ok(())
}

fn finding(rel: &str, message: String, target: String) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: rel.to_string(),
        line: 1,
        message,
        import: None,
        target: Some(target),
    }
}

fn exists(root: &Path, path: &Path, rel_files: &[String], extracted: &Extracted) -> Result<bool> {
    let opts = Options {
        allow_globs: matches!(
            extracted.matching,
            PathMatch::PathOrGlob | PathMatch::Glob(_)
        ),
        base_dir: extracted.base_dir,
        ..Default::default()
    };
    if matches!(extracted.matching, PathMatch::RepositoryFileGlob) {
        let matcher = no_mistakes_rule_kernel::validate_options::repository_glob(&extracted.value)?
            .compile_matcher();
        Ok(rel_files.iter().any(|rel| matcher.is_match(rel)))
    } else {
        let value = match &extracted.matching {
            PathMatch::Glob(glob) => glob,
            _ => &extracted.value,
        };
        reference_exists(root, path, &opts, value, rel_files)
    }
}
