use globset::{Glob, GlobMatcher};
use no_mistakes_core::codebase::ts_resolver::normalize_path;
use no_mistakes_invocation::platform::path::os_path_to_slash_string;
use no_mistakes_rule_kernel::paths::split_glob_directory;
use std::path::{Path, PathBuf};

pub(in crate::forbidden_dependencies) enum PathSelector {
    Literal(PathBuf),
    Pattern {
        matcher: GlobMatcher,
        /// The folder the pattern starts from; empty for an absolute pattern.
        base: PathBuf,
    },
}

impl PathSelector {
    pub(super) fn new(root: &Path, raw: &str) -> anyhow::Result<Self> {
        let path = normalize_path(&no_mistakes_core::config::resolve(root, Path::new(raw)));
        Ok(match parse_glob(root, raw, &path)? {
            Some((glob, base)) => Self::Pattern {
                matcher: glob.compile_matcher(),
                base,
            },
            None => Self::Literal(path),
        })
    }

    pub(super) fn matches(&self, root: &Path, path: &Path) -> bool {
        match self {
            Self::Literal(prefix) => path.starts_with(prefix),
            Self::Pattern { matcher, base } => match path.strip_prefix(base) {
                Ok(below) => matcher.is_match(below),
                Err(_) => base == root && matcher.is_match(path),
            },
        }
    }
}

pub(crate) fn validate(root: &Path, raw: &str) -> Result<(), globset::Error> {
    parse_glob(
        root,
        raw,
        &normalize_path(&no_mistakes_core::config::resolve(root, Path::new(raw))),
    )
    .map(drop)
}

fn parse_glob(
    root: &Path,
    raw: &str,
    path: &Path,
) -> Result<Option<(Glob, PathBuf)>, globset::Error> {
    let authored = Path::new(raw)
        .strip_prefix(root)
        .unwrap_or_else(|_| Path::new(raw))
        .as_os_str()
        .to_str()
        .unwrap_or(raw);
    // Existing paths retain their literal meaning, even with glob syntax.
    if !authored.contains(['*', '?', '[', '{']) || path.is_file() || path.is_dir() {
        return Ok(None);
    }
    // Keep the invocation root out of glob syntax (it may itself contain brackets).
    let (base, pattern) = match path.strip_prefix(root) {
        Ok(relative) => (root.to_path_buf(), os_path_to_slash_string(relative)),
        Err(_) => below_ancestor(root, authored)
            .unwrap_or_else(|| (PathBuf::new(), os_path_to_slash_string(path))),
    };
    if pattern != authored {
        Glob::new(authored)?;
    }
    Glob::new(&pattern).map(|glob| Some((glob, base)))
}

/// A `../` pattern as a folder above `root` and the glob below it.
fn below_ancestor(root: &Path, authored: &str) -> Option<(PathBuf, String)> {
    let relative = normalize_path(Path::new(authored));
    let relative = Some(relative).filter(|path| path.is_relative())?;
    split_glob_directory(root, &os_path_to_slash_string(&relative))
}

#[cfg(test)]
#[path = "path_selector_tests.rs"]
mod tests;
