use anyhow::Result;
use globset::{GlobBuilder, GlobMatcher, GlobSet, GlobSetBuilder};
use std::path::Path;

mod brace_range;
mod char_class;
mod extglob;
mod extglob_parse;
mod vitest;
pub use vitest::{grouped_witness, VitestGlobSet};

pub use brace_range::expand_brace_ranges;

/// Splits a workspace glob into `(excluded, normalized_pattern)`.
///
/// A leading `!` marks an exclusion pattern unless it begins an extglob
/// negation (`!(...)`), which is a positive match pattern.
pub fn split_workspace_pattern(pattern: &str) -> (bool, String) {
    let (excluded, raw) = match pattern.strip_prefix('!') {
        Some(rest) if !rest.starts_with('(') => (true, rest),
        _ => (false, pattern),
    };
    (excluded, crate::paths::normalize_glob(raw))
}

pub enum WorkspaceGlob {
    Globset(GlobMatcher),
    ExtGlob(extglob::ExtGlobPattern),
}

impl WorkspaceGlob {
    pub fn compile(normalized_pattern: &str) -> Result<Self> {
        let expanded = expand_brace_ranges(normalized_pattern);
        if extglob::has_extglob(&expanded) {
            return Ok(Self::ExtGlob(extglob::ExtGlobPattern::compile(&expanded)?));
        }
        let glob = GlobBuilder::new(&expanded)
            .literal_separator(true)
            .build()?;
        Ok(Self::Globset(glob.compile_matcher()))
    }

    pub fn is_match(&self, path: &str) -> bool {
        match self {
            Self::Globset(matcher) => matcher.is_match(path),
            Self::ExtGlob(pattern) => pattern.is_match(path),
        }
    }

    pub fn is_match_path(&self, path: &Path) -> bool {
        let slash = no_mistakes_invocation::platform::path::os_path_to_slash_string(path);
        self.is_match(&slash)
    }
}

pub struct WorkspaceGlobSet {
    globset: Option<GlobSet>,
    extglobs: Vec<extglob::ExtGlobPattern>,
}

impl WorkspaceGlobSet {
    pub fn build(patterns: &[String], excluded: bool) -> Result<Self> {
        Self::build_inner(patterns, excluded, true)
    }

    pub fn build_lossy(patterns: &[String], excluded: bool) -> Self {
        Self::build_inner(patterns, excluded, false)
            .expect("lossy workspace globset build should not fail")
    }

    fn build_inner(patterns: &[String], excluded: bool, strict: bool) -> Result<Self> {
        let mut builder = GlobSetBuilder::new();
        let mut has_globset = false;
        let mut extglobs = Vec::new();

        for raw in patterns {
            let (is_excluded, normalized) = split_workspace_pattern(raw);
            if is_excluded != excluded {
                continue;
            }
            let expanded = expand_brace_ranges(&normalized);
            if extglob::has_extglob(&expanded) {
                match extglob::ExtGlobPattern::compile(&expanded) {
                    Ok(compiled) => extglobs.push(compiled),
                    Err(err) if strict => return Err(err),
                    Err(_) => continue,
                }
            } else {
                match GlobBuilder::new(&expanded).literal_separator(true).build() {
                    Ok(glob) => {
                        builder.add(glob);
                        has_globset = true;
                    }
                    Err(err) if strict => return Err(err.into()),
                    Err(_) => continue,
                }
            }
        }

        let globset = if has_globset {
            Some(builder.build()?)
        } else {
            None
        };
        Ok(Self { globset, extglobs })
    }

    pub fn is_match(&self, path: &str) -> bool {
        self.globset.as_ref().is_some_and(|set| set.is_match(path))
            || self.extglobs.iter().any(|pattern| pattern.is_match(path))
    }

    pub fn is_match_path(&self, path: &Path) -> bool {
        let slash = no_mistakes_invocation::platform::path::os_path_to_slash_string(path);
        self.is_match(&slash)
    }
}

#[cfg(test)]
mod tests;
