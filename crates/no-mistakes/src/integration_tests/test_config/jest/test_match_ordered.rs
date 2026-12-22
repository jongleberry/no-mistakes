use super::mapper::slash_path;
use super::test_match::{classify_positive_syntax, push_warning, resolve_root_dir_relative};
use super::test_match_syntax::{
    classify_glob_syntax, glob_escape_literal, is_applicable_jest_negation, GlobSyntax,
};
use crate::codebase::playwright_facts::test_patterns::PatternWarning;
use no_mistakes_rule_kernel::workspace_glob::WorkspaceGlob;
use std::path::Path;

pub(super) struct OrderedTestMatch {
    has_positive: bool,
    rules: Vec<(bool, WorkspaceGlob)>,
}

impl OrderedTestMatch {
    /// Matches against the normalized full slash path (as Jest's micromatch does).
    pub(super) fn is_match(&self, full_slash_path: &str) -> bool {
        let target = full_slash_path.trim_start_matches('/');
        let mut matched = !self.has_positive;
        for (is_negated, rule) in &self.rules {
            if rule.is_match(target) {
                matched = !*is_negated;
            }
        }
        matched
    }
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
        if raw == "!" || raw.starts_with("!!") || raw.starts_with("!(") {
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
        let syntax = if is_negated {
            classify_glob_syntax(inner)
        } else {
            classify_positive_syntax(inner)
        };
        let compiled = match syntax {
            GlobSyntax::PlainGlob | GlobSyntax::Extglob => {
                compile_full_path_glob(effective_root_dir, is_negated, inner)
            }
            GlobSyntax::Unsupported => None,
        };
        match compiled {
            Some(rule) => rules.push((is_negated, rule)),
            None => {
                push_warning(warnings, config_path, raw);
                if !is_negated {
                    return None;
                }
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
        if !inner.starts_with("**/") && inner != "**" {
            return format!(
                "{}/{}",
                glob_escape_literal(&slash_path(effective_root_dir)),
                inner
            );
        }
    }
    inner.to_string()
}

pub(super) fn compile_full_path_glob(
    root: &Path,
    negated: bool,
    inner: &str,
) -> Option<WorkspaceGlob> {
    // Jest accepts bare alternations. WorkspaceGlob spells them @(a|b).
    let mut pattern = String::new();
    for ch in inner.chars() {
        if ch == '(' && !pattern.ends_with(['?', '*', '+', '@']) {
            pattern.push('@');
        }
        pattern.push(ch);
    }
    // A trailing slash before ** requires a descendant in Jest.
    if pattern.ends_with("/**") {
        pattern.push_str("/*");
    }
    let full = expand_full_path_pattern(root, negated, &pattern);
    WorkspaceGlob::compile(full.trim_start_matches('/')).ok()
}
