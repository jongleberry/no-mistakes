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
pub use extract::{extract, is_supported_preset, matches_preset};
pub use pnpm::workspace_filters;
pub use types::{Extracted, PathMatch};
pub fn push_missing(
    root: &Path,
    path: &Path,
    rel: &str,
    rel_files: &[String],
    findings: &mut Vec<RuleFinding>,
    extracted: Extracted,
) -> Result<()> {
    let opts = Options {
        allow_globs: matches!(
            extracted.matching,
            PathMatch::PathOrGlob | PathMatch::Glob(_)
        ),
        base_dir: extracted.base_dir,
        ..Default::default()
    };
    let exists = if matches!(extracted.matching, PathMatch::RepositoryFileGlob) {
        let matcher = no_mistakes_rule_kernel::validate_options::repository_glob(&extracted.value)?
            .compile_matcher();
        rel_files.iter().any(|rel| matcher.is_match(rel))
    } else {
        let value = match &extracted.matching {
            PathMatch::Glob(glob) => glob,
            _ => &extracted.value,
        };
        reference_exists(root, path, &opts, value, rel_files)?
    };
    if !exists {
        findings.push(RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: RULE_ID.to_string(),
            file: rel.to_string(),
            line: 1,
            message: format!(
                "{rel}: config path `{}` from `{}` does not exist",
                extracted.value, extracted.field
            ),
            import: None,
            target: Some(extracted.value),
        });
    }
    Ok(())
}
