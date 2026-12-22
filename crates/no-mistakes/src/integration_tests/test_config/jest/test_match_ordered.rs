use super::mapper::slash_path;
use super::test_match::{classify_positive_syntax, push_warning, resolve_root_dir_relative};
use super::test_match_regex::compile_full_path_regex;
use super::test_match_syntax::{
    build_literal_separator_globset, classify_glob_syntax, glob_escape_literal,
    is_applicable_jest_negation, GlobSyntax,
};
use crate::codebase::playwright_facts::test_patterns::PatternWarning;
use globset::GlobSet;
use regex::Regex;
use std::path::Path;

enum CompiledRule {
    Glob(GlobSet),
    Regex(Regex),
}

impl CompiledRule {
    fn is_match(&self, target: &str) -> bool {
        match self {
            Self::Glob(set) => set.is_match(target),
            Self::Regex(re) => re.is_match(target),
        }
    }
}

pub(super) struct OrderedTestMatch {
    has_positive: bool,
    rules: Vec<(bool, CompiledRule)>,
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
        let syntax = if is_negated {
            classify_glob_syntax(inner)
        } else {
            classify_positive_syntax(inner)
        };
        let compiled = match syntax {
            GlobSyntax::PlainGlob => {
                let full_pattern = expand_full_path_pattern(effective_root_dir, is_negated, inner);
                build_literal_separator_globset(&[full_pattern])
                    .ok()
                    .map(CompiledRule::Glob)
            }
            GlobSyntax::Extglob => compile_full_path_regex(effective_root_dir, is_negated, inner)
                .map(CompiledRule::Regex),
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
    }
    inner.to_string()
}
