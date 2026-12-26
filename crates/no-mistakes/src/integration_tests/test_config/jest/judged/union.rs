//! Unions per-object `testMatch` `(include, exclude)` pairs so negations stay scoped.

use super::super::materialize::MaterializeContext;
use super::super::test_match::{is_supported_positive, normalize_pattern};
use crate::codebase::test_discovery::literal_path_glob;
use crate::codebase::ts_source::relative_slash_path;
use crate::fx::PathSet;
use crate::integration_tests::project_config::build_globset;
use crate::integration_tests::types::{UnreadJestOption, UnreadJestReason};
use anyhow::Result;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

fn is_negated(pattern: &str) -> bool {
    pattern.starts_with('!') && !pattern.starts_with("!(")
}

/// Drops negation-only `testMatch` override lists when another object or
/// `testRegex` supplies a positive matcher, so the override cannot widen to `**/*`.
pub(super) fn drop_negation_only_groups(
    groups: &mut Vec<Vec<String>>,
    test_regex: Option<&[String]>,
) {
    let has_positive = test_regex.is_some_and(|list| !list.is_empty())
        || groups
            .iter()
            .any(|patterns| patterns.iter().any(|pattern| !is_negated(pattern)));
    if has_positive {
        groups.retain(|patterns| !patterns.is_empty() && !patterns.iter().all(|p| is_negated(p)));
    }
}

pub(super) fn filter_supported_patterns(
    ctx: &MaterializeContext<'_>,
    root_dir: &Path,
    lines: &BTreeMap<String, (PathBuf, u32)>,
    patterns: &mut Vec<String>,
    unread: &mut Vec<UnreadJestOption>,
) {
    for pattern in patterns.iter_mut() {
        *pattern = normalize_pattern(pattern);
    }
    let mut first_dropped = None;
    patterns.retain(|pattern| {
        let keep = is_negated(pattern) || is_supported_positive(root_dir, pattern);
        if !keep {
            first_dropped.get_or_insert_with(|| pattern.clone());
        }
        keep
    });
    if let Some(pattern) = first_dropped {
        if unread.iter().all(|option| option.key != "testMatch") {
            let (path, line) = lines
                .get(&pattern)
                .cloned()
                .unwrap_or_else(|| (ctx.root.join(ctx.raw_config), 1));
            unread.push(UnreadJestOption {
                key: "testMatch",
                path,
                line,
                reason: UnreadJestReason::UnsupportedPattern(pattern),
            });
        }
    }
    // Without a readable pattern, negated ones alone would name every file.
    if !unread.is_empty() && patterns.iter().all(|p| is_negated(p)) {
        patterns.clear();
    }
}

pub(super) fn union_groups(
    root: &Path,
    visible_files: Option<&PathSet>,
    groups: Vec<(Vec<String>, Vec<String>)>,
) -> Result<(Vec<String>, Vec<String>)> {
    let mut include = Vec::new();
    let mut compiled = Vec::new();
    for (inc, exc) in groups {
        include.extend(inc.iter().cloned());
        compiled.push((build_globset(&inc)?, build_globset(&exc)?));
    }
    include.sort();
    include.dedup();
    let Some(visible_files) = visible_files else {
        return Ok((include, Vec::new()));
    };
    let union_set = build_globset(&include)?;
    let mut exclude = visible_files
        .iter()
        .filter_map(|path| {
            let rel = relative_slash_path(root, path);
            if !union_set.is_match(&rel) {
                return None;
            }
            let kept = compiled
                .iter()
                .any(|(inc, exc)| inc.is_match(&rel) && !exc.is_match(&rel));
            (!kept).then(|| literal_path_glob(&rel))
        })
        .collect::<Vec<_>>();
    exclude.sort();
    exclude.dedup();
    Ok((include, exclude))
}
