use super::test_match_syntax::{
    build_literal_separator_globset, has_unsupported_glob_syntax, is_applicable_jest_negation,
};
use crate::codebase::playwright_facts::test_patterns::PatternWarning;
use crate::integration_tests::project_config::{build_globset, prefix_globs};
use globset::GlobSet;
use std::path::{Path, PathBuf};

pub(super) struct OrderedTestMatch {
    has_positive: bool,
    rules: Vec<(bool, GlobSet)>,
}

impl OrderedTestMatch {
    pub(super) fn is_match(&self, rel: &str) -> bool {
        let mut matched = !self.has_positive;
        for (is_negated, set) in &self.rules {
            if set.is_match(rel) {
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
        if rest.starts_with("**/") {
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
    root: &Path,
    effective_root_dir: &Path,
    effective_roots: &[PathBuf],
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
        if has_unsupported_glob_syntax(inner) {
            push_warning(warnings, config_path, raw);
            if !is_negated {
                return None;
            }
            continue;
        }
        let expanded = expand_test_match_pattern(root, effective_root_dir, effective_roots, inner);
        match build_literal_separator_globset(&expanded) {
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
