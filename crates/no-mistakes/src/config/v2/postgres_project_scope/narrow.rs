use anyhow::{bail, Result};
use globset::GlobBuilder;
use no_mistakes_rule_kernel::paths::{after_directory, glob_in_directory, literal_path_glob};

/// Project-root prefix used when a repository-relative pattern is required.
pub(crate) fn root_prefix(root: Option<&str>) -> Option<&str> {
    let root = root?.trim().trim_matches('/');
    if root.is_empty() || root == "." {
        None
    } else {
        Some(root)
    }
}

pub(crate) fn prefix_pattern(root: Option<&str>, pattern: &str) -> String {
    let pattern = pattern.trim().trim_start_matches("./");
    match root_prefix(root) {
        Some(root) if !pattern.is_empty() => format!("{root}/{pattern}"),
        Some(root) => root.to_string(),
        None => pattern.to_string(),
    }
}

/// [`prefix_pattern`] for a glob: the project root names a folder, not glob syntax.
pub(crate) fn prefix_glob(root: Option<&str>, pattern: &str) -> String {
    let pattern = pattern.trim().trim_start_matches("./");
    match root_prefix(root) {
        Some(root) if !pattern.is_empty() => glob_in_directory(root, pattern),
        Some(root) => literal_path_glob(root),
        None => pattern.to_string(),
    }
}

/// A repository-relative rule pattern may repeat a project root as the project spells
/// it. That part names the folder there too, so only the rest is glob syntax. With
/// several projects, the reading that narrows one of them wins, longest root first.
pub(super) fn literal_project_root(
    roots: &[Option<String>],
    pattern: &str,
    allowed: &[String],
) -> String {
    let mut repeated: Vec<_> = roots
        .iter()
        .filter_map(|root| root_prefix(root.as_deref()))
        .filter_map(|root| Some((root, after_directory(root, pattern)?)))
        .collect();
    repeated.sort_by_key(|(root, _)| std::cmp::Reverse(root.len()));
    let mut readings: Vec<_> = repeated
        .into_iter()
        .map(|(root, rest)| format!("{}{rest}", literal_path_glob(root)))
        .chain([pattern.to_string()])
        .collect();
    let proven = readings
        .iter()
        .position(|reading| narrows_any(reading, allowed));
    readings.swap_remove(proven.unwrap_or(0))
}

fn narrows_any(rule: &str, allowed: &[String]) -> bool {
    allowed.iter().any(|project| proven_narrower(rule, project))
}

/// `rule` is proven narrower than `project` when it is equal, or when
/// `project` ends in `/**` and `rule` stays under that directory with no `..`.
pub(super) fn proven_narrower(rule: &str, project: &str) -> bool {
    if rule == project {
        return true;
    }
    let Some(directory) = project.strip_suffix("/**") else {
        return false;
    };
    if has_parent_segment(rule) {
        return false;
    }
    if directory.is_empty() {
        return !rule.starts_with('/');
    }
    rule.starts_with(&format!("{directory}/"))
}

pub(super) fn escapes_project_root(root: Option<&str>, pattern: &str) -> bool {
    let form = prefix_pattern(root, pattern);
    let mut stack = Vec::new();
    for part in form.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            if stack.pop().is_none() {
                return true;
            }
            continue;
        }
        stack.push(part);
    }
    match root_prefix(root) {
        Some(root) => {
            let root_parts: Vec<&str> = root.split('/').filter(|part| !part.is_empty()).collect();
            stack.len() < root_parts.len() || stack[..root_parts.len()] != root_parts[..]
        }
        None => false,
    }
}

pub(super) fn prove_patterns(
    rule: &str,
    label: &str,
    patterns: &[String],
    allowed: &[String],
    roots: &[Option<String>],
) -> Result<()> {
    for pattern in patterns {
        let literal = literal_project_root(roots, pattern, allowed);
        // The message shows the pattern as the author wrote it.
        validate_glob(&literal, &format!("{rule} {label}"))
            .map_err(|error| anyhow::anyhow!(error.to_string().replace(&literal, pattern)))?;
        if !narrows_any(&literal, allowed) {
            bail!(
                "{rule} {label} `{pattern}` is not a proven narrower glob; an unproven pattern is a config error"
            );
        }
    }
    Ok(())
}

pub(super) fn validate_glob(pattern: &str, key: &str) -> Result<()> {
    GlobBuilder::new(pattern.trim_start_matches("./"))
        .literal_separator(false)
        .build()
        .map(|_| ())
        .map_err(|err| anyhow::anyhow!("{key} contains invalid glob `{pattern}`: {err}"))
}

fn has_parent_segment(pattern: &str) -> bool {
    pattern.split('/').any(|part| part == "..")
}
