use super::unanalyzable_warning;
use crate::tests::Warning;
use globset::GlobMatcher;
use wax::Pattern as _;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tool {
    Turbo,
    Nx,
}

/// One authored task input with its tokens resolved.
#[derive(Debug)]
pub(super) struct TaskGlob {
    pub(super) negated: bool,
    /// Repository directory the pattern is under; empty for the root.
    pub(super) base: String,
    pub(super) pattern: String,
    /// The authored text has no wildcard, so it names a file or a directory.
    pub(super) literal: bool,
}

impl TaskGlob {
    pub(super) fn new(tool: Tool, negated: bool, base: &str, pattern: &str) -> Self {
        Self {
            negated,
            base: base.to_string(),
            pattern: pattern.to_string(),
            literal: is_literal(tool, pattern),
        }
    }

    /// Selects every file in the repository, for an inclusion that cannot be read.
    pub(super) fn everything() -> Self {
        Self::new(Tool::Nx, false, "", "**")
    }
}

#[derive(Debug)]
pub(super) enum Matcher {
    Nx(GlobMatcher),
    Turbo(Box<wax::Glob<'static>>),
    /// A path and everything under it; empty is the whole repository.
    Under(String),
}

impl Matcher {
    fn is_match(&self, path: &str) -> bool {
        match self {
            Self::Nx(glob) => glob.is_match(path),
            Self::Turbo(glob) => glob.is_match(path),
            Self::Under(dir) => is_under(dir, path),
        }
    }
}

fn is_under(dir: &str, path: &str) -> bool {
    dir.is_empty()
        || path
            .strip_prefix(dir)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// A path is selected when an inclusion matches it and no exclusion does, in either order.
#[derive(Debug, Default)]
pub(super) struct FileSet {
    pub(super) includes: Vec<Matcher>,
    pub(super) excludes: Vec<Matcher>,
    /// Exclusions that apply only to files outside `package`.
    pub(super) outside_excludes: Vec<Matcher>,
    pub(super) package: String,
}

impl FileSet {
    pub(super) fn everything() -> Self {
        Self {
            includes: vec![Matcher::Under(String::new())],
            ..Self::default()
        }
    }

    /// Whether an inclusion of the whole repository has no exclusion beside it.
    pub(super) fn selects_everything(&self) -> bool {
        self.excludes.is_empty()
            && self.outside_excludes.is_empty()
            && self.includes.iter().any(|matcher| {
                matches!(matcher, Matcher::Under(dir) if dir.is_empty())
                    || matches!(matcher, Matcher::Nx(glob) if matches!(glob.glob().glob(), "**" | "**/*"))
            })
    }

    pub(super) fn matches(&self, path: &str) -> bool {
        self.includes.iter().any(|glob| glob.is_match(path))
            && !self.excludes(path)
            && (is_under(&self.package, path)
                || !self.outside_excludes.iter().any(|glob| glob.is_match(path)))
    }

    pub(super) fn excludes(&self, path: &str) -> bool {
        self.excludes.iter().any(|glob| glob.is_match(path))
    }
}

/// Splits the `!` off an authored entry. `None` drops the entry, with a warning.
pub(super) fn split_entry<'a>(
    entry: &'a str,
    file: &str,
    warnings: &mut Vec<Warning>,
) -> Option<(bool, &'a str)> {
    let trimmed = entry.trim();
    let (negated, rest) = trimmed
        .strip_prefix('!')
        .map_or((false, trimmed), |rest| (true, rest));
    let body = rest.trim();
    let padded = trimmed != entry || body != rest;
    let (message, kept) = if body.is_empty() {
        ("ignoring blank task input pattern", false)
    } else if padded && negated {
        // The tools keep the whitespace, so trimming it could exclude more than they do.
        ("ignoring the exclusion with surrounding whitespace", false)
    } else if padded {
        ("ignoring the whitespace around task input pattern", true)
    } else {
        return Some((negated, body));
    };
    warnings.push(unanalyzable_warning(file, format!("{message} `{entry}`")));
    kept.then_some((negated, body))
}

/// Whether `pattern` has no wildcard. An escaped character is text to both tools, and Nx
/// also reads a `(...)` group as a pattern.
pub(super) fn is_literal(tool: Tool, pattern: &str) -> bool {
    let mut chars = pattern.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                chars.next();
            }
            '*' | '?' | '[' | '{' => return false,
            '}' | '(' if tool == Tool::Nx => return false,
            _ => {}
        }
    }
    true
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

// These expressions distinguish directory prefixes during link traversal.
// Full-path decisions still use the tool's matcher and exclusion policy.
impl super::CompiledTaskInputs {
    pub(crate) fn prefix_patterns(&self, expressions: &mut Vec<String>) {
        for set in &self.groups {
            let under = |dir: &str| format!("^{}(?:/.*)?$", regex::escape(dir));
            expressions.push(under(&set.package));
            for matcher in set
                .includes
                .iter()
                .chain(&set.excludes)
                .chain(&set.outside_excludes)
            {
                match matcher {
                    Matcher::Nx(glob) => expressions.push(glob.glob().regex().to_owned()),
                    Matcher::Under(dir) => expressions.push(under(dir)),
                    Matcher::Turbo(glob) => {
                        let pattern = glob.to_string();
                        let expression = globset::GlobBuilder::new(&pattern)
                            .literal_separator(true)
                            .backslash_escape(true)
                            .build()
                            .map_or_else(|_| ".*".to_owned(), |glob| glob.regex().to_owned());
                        expressions.push(expression);
                    }
                }
            }
        }
    }
}
