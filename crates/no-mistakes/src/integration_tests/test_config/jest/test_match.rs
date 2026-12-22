use super::mapper::slash_path;
use super::test_match_syntax::{
    build_literal_separator_globset, glob_escape_literal, is_applicable_jest_negation,
    is_supported_ordered_glob,
};
use crate::codebase::playwright_facts::test_patterns::PatternWarning;
use crate::codebase::ts_resolver::normalize_path;
use crate::integration_tests::project_config::{build_globset, prefix_globs};
use globset::GlobSet;
use std::path::{Path, PathBuf};

pub(super) struct OrderedTestMatch {
    has_positive: bool,
    rules: Vec<(bool, GlobSet)>,
}

impl OrderedTestMatch {
    /// Matches against the normalized full slash path (as Jest's micromatch does).
    pub(super) fn is_match(&self, full_slash_path: &str) -> bool {
        let target = full_slash_path.trim_start_matches('/');
        let mut matched = !self.has_positive;
        for (is_negated, set) in &self.rules {
            if set.is_match(target) {
                matched = !*is_negated;
            }
        }
        matched
    }
}

pub(super) fn expand_test_match_pattern(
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
        let (base, tail) = resolve_root_dir_relative(effective_root_dir, rest);
        if tail.starts_with("**/") {
            let mut out: Vec<String> = effective_roots
                .iter()
                .flat_map(|dir| prefix_globs(root, dir, &[tail.to_string()]))
                .collect();
            if tail[3..].contains('/') {
                out.push(tail.to_string());
            }
            return out;
        }
        return prefix_globs(root, &base, &[tail.to_string()]);
    }
    let normalized = raw.strip_prefix("./").unwrap_or(raw).to_string();
    let mut out: Vec<String> = effective_roots
        .iter()
        .flat_map(|dir| prefix_globs(root, dir, std::slice::from_ref(&normalized)))
        .collect();
    if normalized.starts_with("**/") && normalized[3..].contains('/') {
        out.push(normalized);
    }
    out
}

pub(super) fn build_test_match_include_globs(
    root: &Path,
    effective_root_dir: &Path,
    effective_roots: &[PathBuf],
    patterns: &[String],
    warnings: &mut Vec<PatternWarning>,
    config_path: &Path,
) -> Vec<String> {
    let mut include = Vec::new();
    let mut has_positive = false;
    let mut widen_to_roots = false;
    for raw in patterns {
        if raw.starts_with('!') {
            continue;
        }
        has_positive = true;
        let expanded = expand_test_match_pattern(root, effective_root_dir, effective_roots, raw);
        if build_globset(&expanded).is_ok() {
            include.extend(expanded);
        } else {
            push_warning(warnings, config_path, raw);
            widen_to_roots = true;
        }
    }
    if widen_to_roots || (!has_positive && !patterns.is_empty()) {
        for dir in effective_roots {
            include.extend(prefix_globs(root, dir, &["**/*".to_string()]));
        }
    }
    include
}

pub(super) fn compile_ordered_test_match(
    effective_root_dir: &Path,
    patterns: Option<&[String]>,
    has_dynamic: bool,
    warnings: &mut Vec<PatternWarning>,
    config_path: &Path,
) -> Option<OrderedTestMatch> {
    if has_dynamic {
        return None;
    }
    let patterns = patterns?;
    if !patterns.iter().any(|raw| raw.starts_with('!')) {
        return None;
    }
    let mut has_positive = false;
    let mut rules = Vec::with_capacity(patterns.len());
    for raw in patterns {
        if raw == "!" || raw.starts_with("!!") {
            push_warning(warnings, config_path, raw);
            return None;
        }
        let (is_negated, inner) = match raw.strip_prefix('!') {
            Some(rest) => (true, rest),
            None => {
                has_positive = true;
                (false, raw.as_str())
            }
        };
        if is_negated && !is_applicable_jest_negation(inner) {
            push_warning(warnings, config_path, raw);
            continue;
        }
        let syntax_target = if !is_negated {
            inner
                .strip_prefix("<rootDir>/")
                .or_else(|| (inner == "<rootDir>").then_some(""))
                .unwrap_or(inner)
        } else {
            inner
        };
        if !syntax_target.is_empty() && !is_supported_ordered_glob(syntax_target) {
            push_warning(warnings, config_path, raw);
            if !is_negated {
                return None;
            }
            continue;
        }
        let full_pattern = expand_full_path_pattern(effective_root_dir, is_negated, inner);
        match build_literal_separator_globset(&[full_pattern]) {
            Ok(set) => rules.push((is_negated, set)),
            Err(_) => {
                if !is_negated {
                    return None;
                }
                push_warning(warnings, config_path, raw);
            }
        }
    }
    Some(OrderedTestMatch {
        has_positive,
        rules,
    })
}

fn expand_full_path_pattern(effective_root_dir: &Path, is_negated: bool, inner: &str) -> String {
    if !is_negated {
        if inner == "<rootDir>" {
            return glob_escape_literal(&slash_path(effective_root_dir));
        }
        if let Some(rest) = inner.strip_prefix("<rootDir>/") {
            let (base, tail) = resolve_root_dir_relative(effective_root_dir, rest);
            let escaped_base = glob_escape_literal(&slash_path(&base));
            return format!("{escaped_base}/{tail}");
        }
    }
    inner.to_string()
}

fn resolve_root_dir_relative<'a>(effective_root_dir: &Path, rest: &'a str) -> (PathBuf, &'a str) {
    let mut base = effective_root_dir.to_path_buf();
    let mut tail = rest;
    while let Some(after) = tail.strip_prefix("../") {
        base = normalize_path(&base.join(".."));
        tail = after;
    }
    (base, tail)
}

fn push_warning(warnings: &mut Vec<PatternWarning>, path: &Path, raw: &str) {
    if !warnings
        .iter()
        .any(|w| w.property == "testMatch" && w.expression == raw)
    {
        warnings.push(PatternWarning {
            path: path.to_path_buf(),
            line: 1,
            property: "testMatch".into(),
            expression: raw.to_string(),
        });
    }
}
