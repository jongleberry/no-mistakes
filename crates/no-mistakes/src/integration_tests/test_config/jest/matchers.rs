use super::mapper::slash_path;
use crate::codebase::dependencies::VITEST_JEST_TEST_GLOBS;
use crate::codebase::test_discovery::literal_path_glob;
use crate::codebase::ts_source::relative_slash_path;
use crate::fx::PathSet;
use crate::integration_tests::project_config::{build_globset, prefix_globs};
use anyhow::Result;
use regex::Regex;
use std::path::{Path, PathBuf};

pub(super) fn build_include_globs(
    root: &Path,
    effective_root_dir: &Path,
    effective_roots: &[PathBuf],
    test_match: Option<&[String]>,
    test_regex: Option<&[String]>,
    visible_files: Option<&PathSet>,
) -> Result<Vec<String>> {
    let configured = test_match.is_some() || test_regex.is_some();
    let mut include = Vec::new();
    if let Some(patterns) = test_match {
        for raw in patterns {
            include.extend(expand_test_match_pattern(
                root,
                effective_root_dir,
                effective_roots,
                raw,
            ));
        }
    }
    if let Some(patterns) = test_regex {
        include.extend(regex_matched_files(
            root,
            effective_roots,
            patterns,
            visible_files,
        )?);
    }
    if include.is_empty() && !configured {
        let defaults = VITEST_JEST_TEST_GLOBS
            .iter()
            .map(|p| (*p).to_string())
            .collect::<Vec<_>>();
        for dir in effective_roots {
            include.extend(prefix_globs(root, dir, &defaults));
        }
    }
    include.sort();
    include.dedup();
    Ok(include)
}

fn expand_test_match_pattern(
    root: &Path,
    effective_root_dir: &Path,
    effective_roots: &[PathBuf],
    raw: &str,
) -> Vec<String> {
    if raw == "<rootDir>" {
        return effective_roots
            .iter()
            .flat_map(|dir| prefix_globs(root, dir, &[".".to_string()]))
            .collect();
    }
    if let Some(rest) = raw.strip_prefix("<rootDir>/") {
        if rest.starts_with("**/") || rest.starts_with('*') {
            return effective_roots
                .iter()
                .flat_map(|dir| prefix_globs(root, dir, &[rest.to_string()]))
                .collect();
        }
        return prefix_globs(root, effective_root_dir, &[rest.to_string()]);
    }
    let normalized = raw.strip_prefix("./").unwrap_or(raw).to_string();
    effective_roots
        .iter()
        .flat_map(|dir| prefix_globs(root, dir, std::slice::from_ref(&normalized)))
        .collect()
}

fn regex_matched_files(
    root: &Path,
    effective_roots: &[PathBuf],
    patterns: &[String],
    visible_files: Option<&PathSet>,
) -> Result<Vec<String>> {
    if patterns.is_empty() {
        return Ok(Vec::new());
    }
    let regexes = patterns
        .iter()
        .map(|pattern| {
            Regex::new(pattern)
                .map_err(|error| anyhow::anyhow!("invalid Jest testRegex `{pattern}`: {error}"))
        })
        .collect::<Result<Vec<_>>>()?;
    let Some(visible_files) = visible_files else {
        return Ok(Vec::new());
    };
    let mut matched = visible_files
        .iter()
        .filter(|path| effective_roots.iter().any(|dir| path.starts_with(dir)))
        .filter(|path| {
            let full = slash_path(path);
            regexes.iter().any(|regex| regex.is_match(&full))
        })
        .map(|path| literal_path_glob(&relative_slash_path(root, path)))
        .collect::<Vec<_>>();
    matched.sort();
    matched.dedup();
    Ok(matched)
}

pub(super) fn build_exclude_globs(
    root: &Path,
    effective_root_dir: &Path,
    effective_roots: &[PathBuf],
    include: &[String],
    ignore_patterns: &[String],
    visible_files: Option<&PathSet>,
) -> Result<Vec<String>> {
    let escaped_root_dir = regex::escape(&slash_path(effective_root_dir));
    let regexes = ignore_patterns
        .iter()
        .map(|pattern| {
            let expanded = pattern.replace("<rootDir>", &escaped_root_dir);
            Regex::new(&expanded).map_err(|error| {
                anyhow::anyhow!("invalid Jest testPathIgnorePatterns `{pattern}`: {error}")
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let Some(visible_files) = visible_files else {
        return Ok(Vec::new());
    };
    let include_set = build_globset(include)?;
    let mut excluded = visible_files
        .iter()
        .filter_map(|path| {
            let rel = relative_slash_path(root, path);
            if !include_set.is_match(&rel) {
                return None;
            }
            // Anchored testMatch paths stay relative to rootDir. Jest only
            // discovers matches inside roots, even when no ignores are set.
            if !effective_roots.iter().any(|dir| path.starts_with(dir)) {
                return Some(literal_path_glob(&rel));
            }
            let full = slash_path(path);
            regexes
                .iter()
                .any(|regex| regex.is_match(&full))
                .then(|| literal_path_glob(&rel))
        })
        .collect::<Vec<_>>();
    excluded.sort();
    excluded.dedup();
    Ok(excluded)
}
