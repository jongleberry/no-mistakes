use crate::paths::normalize_path;
use std::path::{Path, PathBuf};

/// Normalize `./`, duplicate `/`, and literal `..` segments in a glob pattern.
pub fn normalize_glob(pattern: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in pattern.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                let literal_parent = parts.last().is_some_and(|parent| {
                    !parent
                        .chars()
                        .any(|ch| matches!(ch, '*' | '?' | '[' | ']' | '{' | '}' | '\\'))
                });
                if literal_parent {
                    parts.pop();
                } else {
                    parts.push(part);
                }
            }
            _ => parts.push(part),
        }
    }
    parts.join("/")
}

/// `pattern` without its leading `./`. Paths are matched without it, so the check
/// that a configured glob compiles and the matcher that uses it both drop it here.
pub fn without_dot_slash(pattern: &str) -> &str {
    pattern.trim_start_matches("./")
}

/// A glob that matches only `path`. Character classes keep their meaning when a
/// caller turns `\` into `/`; an escaping backslash would not.
pub fn literal_path_glob(path: &str) -> String {
    globset::escape(path).replace('\\', "\\\\")
}

/// `pattern`, relative to `directory`, as a glob relative to the repository. Only
/// `pattern` is glob syntax: a folder such as `app/[slug]` names itself.
pub fn glob_in_directory(directory: &str, pattern: &str) -> String {
    format!("{}/{pattern}", literal_path_glob(directory))
}

/// What follows `directory` in a pattern that repeats it as a path: nothing, or `/…`.
pub fn after_directory<'a>(directory: &str, pattern: &'a str) -> Option<&'a str> {
    pattern
        .strip_prefix(directory)
        .filter(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// A glob built by [`glob_in_directory`] for a message, with the folder unescaped.
/// The longest folder in `directories` that the glob starts with is the one it names.
pub fn authored_glob(directories: &[String], glob: &str) -> String {
    directories
        .iter()
        .filter_map(|directory| {
            let rest = after_directory(&literal_path_glob(directory), glob)?;
            Some((directory, rest))
        })
        .max_by_key(|(directory, _)| directory.len())
        .map_or_else(
            || glob.to_string(),
            |(directory, rest)| format!("{directory}{rest}"),
        )
}

/// Like [`glob_in_directory`], for a pattern that may already repeat `directory`.
pub fn glob_below_directory(directory: &str, pattern: &str) -> String {
    let below = pattern
        .strip_prefix(directory)
        .and_then(|rest| rest.strip_prefix('/'));
    glob_in_directory(directory, below.unwrap_or(pattern))
}

/// The folder that the leading `./` and `../` of `pattern` reach from `directory`,
/// and the glob below it. `None` when they climb past the filesystem root.
pub fn split_glob_directory(directory: &Path, pattern: &str) -> Option<(PathBuf, String)> {
    let mut directory = normalize_path(directory);
    let mut rest = pattern;
    while let Some(below) = rest.strip_prefix("./").unwrap_or(rest).strip_prefix("../") {
        directory = directory.parent()?.to_owned();
        rest = below;
    }
    let rest = rest.strip_prefix("./").unwrap_or(rest).to_owned();
    Some((directory, rest))
}

/// `pattern`, relative to `base`, as a glob relative to `root`.
pub fn rebase_glob(root: &Path, base: &Path, pattern: &str) -> String {
    let pattern = super::relative_slash_path(Path::new(""), &normalize_path(Path::new(pattern)));
    let Some((directory, rest)) = split_glob_directory(base, &pattern) else {
        return pattern;
    };
    let directory = super::relative_slash_path(&normalize_path(root), &directory);
    if directory.is_empty() || directory == "." {
        rest
    } else {
        glob_in_directory(&directory, &rest)
    }
}
