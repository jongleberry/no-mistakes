use super::mapper::slash_path;
use super::matchers::MatchScope;
use super::test_match_ordered::compile_full_path_glob;
use super::test_match_syntax::{classify_glob_syntax, GlobSyntax};
use crate::codebase::playwright_facts::test_patterns::PatternWarning;
use crate::codebase::test_discovery::literal_path_glob;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::relative_slash_path;
use crate::fx::PathSet;
use crate::integration_tests::project_config::{build_globset, prefix_globs};
use std::path::{Path, PathBuf};

pub(super) fn normalize_pattern(raw: &str) -> String {
    let (prefix, body) = raw.strip_prefix('!').map_or(("", raw), |s| ("!", s));
    let path = body
        .split('/')
        .filter(|part| *part != ".")
        .collect::<Vec<_>>()
        .join("/");
    format!("{prefix}{path}")
}

pub(super) fn widen_roots_globs(root: &Path, effective_roots: &[PathBuf]) -> Vec<String> {
    effective_roots
        .iter()
        .flat_map(|dir| prefix_globs(root, dir, &["**/*".to_string()]))
        .collect()
}

fn expand_under_roots(root: &Path, roots: &[PathBuf], pat: &str) -> Vec<String> {
    let mut out: Vec<String> = roots
        .iter()
        .flat_map(|dir| prefix_globs(root, dir, &[pat.to_string()]))
        .collect();
    if matches!(pat.strip_prefix("**/"), Some(a) if a.contains('/')) {
        out.push(pat.to_string());
    }
    out
}

pub(super) fn expand_test_match_pattern(
    root: &Path,
    effective_root_dir: &Path,
    effective_roots: &[PathBuf],
    raw: &str,
) -> Vec<String> {
    if raw == "<rootDir>" {
        return expand_under_roots(root, effective_roots, ".");
    }
    if let Some(rest) = raw.strip_prefix("<rootDir>/") {
        let (base, tail) = resolve_root_dir_relative(effective_root_dir, rest);
        if tail.starts_with("**/") {
            return expand_under_roots(root, effective_roots, tail);
        }
        return prefix_globs(root, &base, &[tail.to_string()]);
    }
    expand_under_roots(root, effective_roots, raw)
}

pub(super) fn build_test_match_include_globs(
    scope: &MatchScope<'_>,
    patterns: &[String],
    has_dynamic: bool,
    visible_files: Option<&PathSet>,
    warnings: &mut Vec<PatternWarning>,
    config_path: &Path,
) -> Vec<String> {
    let mut include = Vec::new();
    let mut has_positive = false;
    let mut widen_to_roots = has_dynamic;
    // A glob relative to `root` cannot name a folder above it, but a full path can.
    let is_above_root =
        scope.root != scope.effective_root_dir && scope.root.starts_with(scope.effective_root_dir);
    for raw in patterns {
        if raw.starts_with('!') && !raw.starts_with("!(") {
            continue;
        }
        has_positive = true;
        match classify_positive_syntax(raw) {
            GlobSyntax::PlainGlob if !(is_above_root && raw.starts_with("<rootDir>/")) => {
                let expanded = expand_test_match_pattern(
                    scope.root,
                    scope.effective_root_dir,
                    scope.effective_roots,
                    raw,
                );
                if build_globset(&expanded).is_ok() {
                    include.extend(expanded);
                } else {
                    push_warning(warnings, config_path, raw);
                    widen_to_roots = true;
                }
            }
            GlobSyntax::PlainGlob | GlobSyntax::Extglob => {
                match (
                    visible_files,
                    compile_full_path_glob(scope.effective_root_dir, false, raw),
                ) {
                    (Some(files), Some(matcher)) => {
                        for path in files {
                            if !scope
                                .effective_roots
                                .iter()
                                .any(|dir| path.starts_with(dir))
                            {
                                continue;
                            }
                            let full = slash_path(path);
                            if matcher.is_match(full.trim_start_matches('/')) {
                                include.push(literal_path_glob(&relative_slash_path(
                                    scope.root, path,
                                )));
                            }
                        }
                    }
                    _ => {
                        push_warning(warnings, config_path, raw);
                        widen_to_roots = true;
                    }
                }
            }
            GlobSyntax::Unsupported => {
                push_warning(warnings, config_path, raw);
                widen_to_roots = true;
            }
        }
    }
    if widen_to_roots || (!has_positive && !patterns.is_empty()) {
        include.extend(widen_roots_globs(scope.root, scope.effective_roots));
    }
    include
}

/// Whether [`build_test_match_include_globs`] reads this pattern without widening.
pub(super) fn is_supported_positive(root_dir: &Path, raw: &str) -> bool {
    match classify_positive_syntax(raw) {
        GlobSyntax::PlainGlob => build_globset(&[raw.replace("<rootDir>", ".")]).is_ok(),
        GlobSyntax::Extglob => compile_full_path_glob(root_dir, false, raw).is_some(),
        GlobSyntax::Unsupported => false,
    }
}

pub(super) fn classify_positive_syntax(raw: &str) -> GlobSyntax {
    if raw == "<rootDir>" {
        return GlobSyntax::PlainGlob;
    }
    let target = raw
        .strip_prefix("<rootDir>/")
        .map(|rest| {
            let mut tail = rest;
            while let Some(after) = tail.strip_prefix("../") {
                tail = after;
            }
            tail
        })
        .unwrap_or(raw);
    classify_glob_syntax(target)
}

pub(super) fn resolve_root_dir_relative<'a>(
    effective_root_dir: &Path,
    rest: &'a str,
) -> (PathBuf, &'a str) {
    let mut base = effective_root_dir.to_path_buf();
    let mut tail = rest;
    while let Some(after) = tail.strip_prefix("../") {
        base = normalize_path(&base.join(".."));
        tail = after;
    }
    (base, tail)
}

pub(super) fn push_warning(warnings: &mut Vec<PatternWarning>, path: &Path, raw: &str) {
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
