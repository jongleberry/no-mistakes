use super::syntax::{nx_spellings, turbo_spellings};
use super::unanalyzable_warning;
use crate::tests::Warning;
use globset::{GlobBuilder, GlobMatcher};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tool {
    Turbo,
    Nx,
}

/// One authored task input with its tokens resolved.
#[derive(Debug)]
pub(super) struct TaskGlob {
    pub(super) negated: bool,
    /// Glob-escaped repository directory the pattern is under; empty for the root.
    base: String,
    pattern: String,
    /// The authored text has no wildcard, so it names a file or a directory.
    literal: bool,
}

impl TaskGlob {
    pub(super) fn new(negated: bool, base_dir: &str, pattern: &str) -> Self {
        Self::with_literal(negated, base_dir, pattern.to_string(), is_literal(pattern))
    }

    /// For a pattern holding escaped token values, whose `literal` comes from the authored text.
    pub(super) fn with_literal(
        negated: bool,
        base_dir: &str,
        pattern: String,
        literal: bool,
    ) -> Self {
        Self {
            negated,
            base: globset::escape(base_dir),
            pattern,
            literal,
        }
    }
}

/// A path is selected when an inclusion matches it and no exclusion does, in either order.
#[derive(Debug, Default)]
pub(super) struct FileSet {
    includes: Vec<GlobMatcher>,
    excludes: Vec<GlobMatcher>,
}

impl FileSet {
    pub(super) fn matches(&self, path: &str) -> bool {
        self.includes.iter().any(|glob| glob.is_match(path))
            && !self.excludes.iter().any(|glob| glob.is_match(path))
    }
}

pub(super) fn is_literal(pattern: &str) -> bool {
    !pattern.contains(['*', '?', '[', '{'])
}

pub(super) fn compile_file_set(
    tool: Tool,
    globs: &[TaskGlob],
    source_file: &str,
    warnings: &mut Vec<Warning>,
) -> FileSet {
    let mut set = FileSet::default();
    for glob in globs {
        let compiled = spellings(tool, glob).and_then(|spellings| {
            spellings
                .iter()
                .flat_map(|spelling| covered(tool, glob, &join(&glob.base, spelling)))
                .map(|covered| build(&covered))
                .collect::<Result<Vec<_>, _>>()
        });
        let target = if glob.negated {
            &mut set.excludes
        } else {
            &mut set.includes
        };
        match compiled {
            Ok(matchers) => target.extend(matchers),
            Err(reason) => {
                // Selecting too much is the safe direction: widen an inclusion to its
                // readable directory and drop an exclusion.
                let consequence = if glob.negated {
                    "ignoring the exclusion".to_string()
                } else {
                    let directory = join(&glob.base, &readable_prefix(&glob.pattern));
                    target.extend(build(&directory));
                    format!("matching `{directory}`")
                };
                warnings.push(unanalyzable_warning(
                    source_file,
                    format!(
                        "cannot evaluate task input glob `{}`: {reason}; {consequence}",
                        glob.pattern
                    ),
                ));
            }
        }
    }
    set
}

fn spellings(tool: Tool, glob: &TaskGlob) -> Result<Vec<String>, String> {
    match tool {
        Tool::Turbo => turbo_spellings(&glob.pattern, glob.negated),
        Tool::Nx => nx_spellings(&glob.pattern, glob.negated),
    }
}

/// The globs one spelling stands for: itself and, where the tool reads it as a directory,
/// everything under it.
fn covered(tool: Tool, glob: &TaskGlob, full: &str) -> Vec<String> {
    let slash = glob.pattern.ends_with('/');
    // Turbo also excludes everything under whatever an exclusion matches.
    let expands = slash || glob.literal || (tool == Tool::Turbo && glob.negated);
    if !expands || full == "**" || full.ends_with("/**") {
        return vec![full.to_string()];
    }
    let under = format!("{full}/**");
    // `dir/` excludes the contents only; as an inclusion it may also name `dir` itself.
    if slash && glob.negated {
        vec![under]
    } else {
        vec![full.to_string(), under]
    }
}

/// The leading directories of `pattern` with no glob syntax, then everything under them.
fn readable_prefix(pattern: &str) -> String {
    let mut prefix: Vec<&str> = pattern
        .split('/')
        .take_while(|segment| !segment.contains(['*', '?', '[', ']', '{', '}', '(', '<', '\\']))
        .collect();
    prefix.push("**");
    prefix.join("/")
}

fn join(base: &str, pattern: &str) -> String {
    let joined = if base.is_empty() {
        pattern.to_string()
    } else {
        format!("{base}/{pattern}")
    };
    match normalize_rel_path(&joined) {
        root if root == "." => "**".to_string(),
        path => path,
    }
}

fn build(glob: &str) -> Result<GlobMatcher, String> {
    GlobBuilder::new(glob)
        .literal_separator(true)
        .backslash_escape(true)
        .empty_alternates(true)
        .build()
        .map(|glob| glob.compile_matcher())
        .map_err(|err| err.to_string())
}

pub(super) fn normalize_rel_path(path: &str) -> String {
    no_mistakes_invocation::RepoPath::normalize_posix_relative(path.trim())
        .trim_end_matches('/')
        .to_string()
}

pub(super) fn normalize_project_root(root: Option<&str>) -> String {
    let Some(raw) = root else {
        return String::new();
    };
    let normalized = normalize_rel_path(raw);
    if normalized == "." {
        String::new()
    } else {
        normalized
    }
}
