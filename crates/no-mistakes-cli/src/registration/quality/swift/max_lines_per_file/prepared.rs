use anyhow::Result;
use no_mistakes_core::codebase::rules::masked_source::FileAllow;
use no_mistakes_core::codebase::rules::path_filter::GlobMatcher;
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_core::codebase::ts_source::relative_slash_path;
use serde::Deserialize;
use std::path::{Path, PathBuf};

pub(crate) const DEFAULT_SRC_MAX: usize = 200;
pub(crate) const DEFAULT_TEST_MAX: usize = 500;
pub(crate) const DEFAULT_TEST_ROOTS: &[&str] = &["**/Tests/**", "**/tests/**", "**/*Tests/**"];

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase")]
pub(crate) struct Options {
    pub(crate) src_max: Option<usize>,
    pub(crate) test_max: Option<usize>,
    pub(crate) excludes: Vec<String>,
    pub(crate) allow: Vec<String>,
    pub(crate) roots: Option<Vec<PathBuf>>,
    pub(crate) test_roots: Option<Vec<String>>,
}

pub(crate) struct PreparedRule {
    src_max: usize,
    test_max: usize,
    pub(crate) roots: Vec<PathBuf>,
    excludes: Vec<String>,
    exclude_globs: GlobMatcher,
    pub(crate) allow: FileAllow,
    pub(crate) test_roots: GlobMatcher,
}

impl PreparedRule {
    pub(crate) fn new(opts: &Options, root: &Path, target_roots: &[PathBuf]) -> Result<Self> {
        let test_root_patterns = effective_test_roots(opts);
        Ok(Self {
            src_max: opts.src_max.unwrap_or(DEFAULT_SRC_MAX),
            test_max: opts.test_max.unwrap_or(DEFAULT_TEST_MAX),
            roots: normalize_roots(opts, root, target_roots),
            exclude_globs: GlobMatcher::new(&opts.excludes, "swift-max-lines-per-file excludes")?,
            excludes: opts.excludes.clone(),
            allow: FileAllow::new(&opts.allow, "swift-max-lines-per-file allow")?,
            test_roots: GlobMatcher::new(
                &test_root_patterns,
                "swift-max-lines-per-file testRoots",
            )?,
        })
    }

    pub(crate) fn is_excluded(&self, root: &Path, path: &Path) -> bool {
        let rel = relative_slash_path(root, path);
        self.excludes
            .iter()
            .any(|exclude| !exclude.is_empty() && rel.contains(exclude.as_str()))
            || self.exclude_globs.is_match(&rel)
    }

    pub(crate) fn limit_for(&self, root: &Path, path: &Path) -> usize {
        if is_test_file(root, path, &self.test_roots) {
            self.test_max
        } else {
            self.src_max
        }
    }
}

pub(crate) fn is_test_file(root: &Path, path: &Path, test_roots: &GlobMatcher) -> bool {
    let rel = relative_slash_path(root, path);
    test_roots.is_match(&rel)
}

pub(crate) fn is_swift_file(path: &Path) -> bool {
    path.extension().and_then(|ext| ext.to_str()) == Some("swift")
}

fn normalize_roots(opts: &Options, root: &Path, target_roots: &[PathBuf]) -> Vec<PathBuf> {
    opts.roots
        .as_deref()
        .map(|roots| {
            roots
                .iter()
                .map(|rule_root| no_mistakes_core::config::resolve(root, rule_root))
                .collect()
        })
        .unwrap_or_else(|| target_roots.to_vec())
        .into_iter()
        .map(|root| normalize_path(&root))
        .collect()
}

fn effective_test_roots(opts: &Options) -> Vec<String> {
    match &opts.test_roots {
        Some(roots) => roots.clone(),
        None => DEFAULT_TEST_ROOTS
            .iter()
            .map(|pattern| (*pattern).to_string())
            .collect(),
    }
}
