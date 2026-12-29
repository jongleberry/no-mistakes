use crate::codebase::glob_normalize;
use crate::codebase::ts_source::relative_slash_path;
use anyhow::Result;
use globset::{Glob, GlobSet, GlobSetBuilder};
use no_mistakes_rule_kernel::paths::{runner_glob, without_dot_slash};
use std::collections::HashSet;
use std::path::Path;

pub(crate) fn prefix_globs(root: &Path, base: &Path, patterns: &[String]) -> Vec<String> {
    let rel = relative_slash_path(root, base);
    let prefix = if rel.is_empty() || rel == "." {
        String::new()
    } else {
        format!("{}/", glob_escape_literal(&rel))
    };
    patterns
        .iter()
        .map(|pattern| format!("{prefix}{}", without_dot_slash(pattern)))
        .collect()
}

pub fn build_globset(patterns: &[String]) -> Result<GlobSet> {
    let mut builder = GlobSetBuilder::new();
    for pattern in patterns {
        builder.add(runner_glob(&glob_normalize::normalize(pattern))?);
    }
    Ok(builder.build()?)
}

fn glob_escape_literal(value: &str) -> String {
    value
        .chars()
        .flat_map(|ch| {
            if matches!(ch, '*' | '?' | '[' | ']' | '{' | '}' | '\\') {
                vec!['\\', ch]
            } else {
                vec![ch]
            }
        })
        .collect()
}

pub(crate) fn expand_explicit_config_values(
    root: &Path,
    patterns: &[String],
    visible_files: &crate::fx::PathSet,
) -> Vec<String> {
    let mut values = Vec::new();
    let mut seen = HashSet::new();
    for pattern in patterns {
        if is_glob(pattern) {
            if let Ok(glob) = Glob::new(without_dot_slash(pattern)) {
                let matcher = glob.compile_matcher();
                let mut matching_entries = Vec::new();
                for file in visible_files {
                    let rel = relative_slash_path(root, file);
                    if matcher.is_match(&rel) {
                        matching_entries.push(rel);
                    }
                }
                matching_entries.sort();
                push_unique(&mut values, &mut seen, matching_entries);
            }
        } else {
            push_unique(&mut values, &mut seen, [pattern.clone()]);
        }
    }
    values
}

fn push_unique(
    values: &mut Vec<String>,
    seen: &mut HashSet<String>,
    items: impl IntoIterator<Item = String>,
) {
    for item in items {
        if seen.insert(item.clone()) {
            values.push(item);
        }
    }
}

pub(crate) fn is_glob(pattern: &str) -> bool {
    pattern.contains('*') || pattern.contains('?') || pattern.contains('[')
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;
