use anyhow::Result;
use globset::GlobSet;
use no_mistakes_rule_kernel::paths::{normalize_path, relative_slash_path};
use no_mistakes_rule_kernel::validate_options::compile_globs;
use std::path::{Path, PathBuf};

pub struct FileMatcher<'a> {
    root: &'a Path,
    target_roots: &'a [PathBuf],
    globs: GlobSet,
}

impl<'a> FileMatcher<'a> {
    pub fn new<'p>(
        root: &'a Path,
        target_roots: &'a [PathBuf],
        patterns: impl Iterator<Item = &'p str>,
    ) -> Result<Self> {
        Ok(Self {
            root,
            target_roots,
            globs: compile_globs(patterns)?,
        })
    }

    pub fn is_match(&self, path: &Path) -> bool {
        self.globs.is_match(relative_slash_path(self.root, path))
            || self
                .target_roots
                .iter()
                .filter(|target_root| *target_root != self.root && path.starts_with(target_root))
                .any(|target_root| self.globs.is_match(relative_slash_path(target_root, path)))
    }

    pub fn is_match_repo_relative(&self, path: &str) -> bool {
        let resolved =
            no_mistakes_invocation::RepoPath::resolve_native_path(self.root, Path::new(path));
        self.is_match(&normalize_path(&resolved))
    }

    pub fn select(&self, files: &[PathBuf]) -> Vec<PathBuf> {
        if self.globs.is_empty() {
            return Vec::new();
        }
        files
            .iter()
            .filter(|path| self.is_match(path))
            .cloned()
            .collect()
    }
}

pub fn matching_files(
    root: &Path,
    patterns: &[String],
    files: &[PathBuf],
    target_roots: &[PathBuf],
) -> Result<Vec<PathBuf>> {
    if patterns.is_empty() {
        return Ok(Vec::new());
    }
    Ok(FileMatcher::new(root, target_roots, patterns.iter().map(String::as_str))?.select(files))
}

pub(crate) fn configured_includes(include: Vec<String>, defaults: &[&str]) -> Vec<String> {
    if include.is_empty() {
        defaults
            .iter()
            .map(|pattern| (*pattern).to_string())
            .collect()
    } else {
        include
    }
}
