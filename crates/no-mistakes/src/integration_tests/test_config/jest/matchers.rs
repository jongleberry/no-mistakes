use super::mapper::slash_path;
use super::test_match::build_test_match_include_globs;
use super::test_match_ordered::compile_ordered_test_match;
use super::JestRawOptions;
use crate::codebase::dependencies::VITEST_JEST_TEST_GLOBS;
use crate::codebase::playwright_facts::test_patterns::PatternWarning;
use crate::codebase::test_discovery::literal_path_glob;
use crate::codebase::ts_source::relative_slash_path;
use crate::fx::PathSet;
use crate::integration_tests::project_config::{build_globset, prefix_globs};
use anyhow::Result;
use regress::Regex;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(super) struct JestPatterns {
    pub path: PathBuf,
    pub warnings: Vec<PatternWarning>,
}

impl JestPatterns {
    pub fn compile(&mut self, property: &str, pattern: &str, expanded: &str) -> Option<Regex> {
        Regex::new(expanded)
            .map_err(|_| {
                self.warnings.push(PatternWarning {
                    path: self.path.clone(),
                    line: 1,
                    property: property.into(),
                    expression: pattern.into(),
                });
            })
            .ok()
    }
}

pub(super) fn build_match_globs(
    root: &Path,
    effective_root_dir: &Path,
    effective_roots: &[PathBuf],
    options: &JestRawOptions,
    visible_files: Option<&PathSet>,
    compiler: &mut JestPatterns,
) -> Result<(Vec<String>, Vec<String>)> {
    let scope = MatchScope {
        root,
        effective_root_dir,
        effective_roots,
    };
    let configured = options.test_match.is_some() || options.test_regex.is_some();
    let mut include = Vec::new();
    if options.test_regex_has_dynamic {
        include.extend(super::test_match::widen_roots_globs(root, effective_roots));
    }
    if let Some(patterns) = options.test_match.as_deref() {
        include.extend(build_test_match_include_globs(
            &scope,
            patterns,
            options.test_match_has_dynamic,
            visible_files,
            &mut compiler.warnings,
            &compiler.path,
        ));
    }
    let mut regex_matched_rels = BTreeSet::new();
    if let Some(patterns) = options.test_regex.as_deref() {
        for (rel, glob) in
            regex_matched_files(root, effective_roots, patterns, visible_files, compiler)?
        {
            regex_matched_rels.insert(rel);
            include.push(glob);
        }
    }
    if options.callback_defaults || (include.is_empty() && !configured) {
        let defaults: Vec<String> = VITEST_JEST_TEST_GLOBS.iter().map(|p| (*p).into()).collect();
        for dir in effective_roots {
            include.extend(prefix_globs(root, dir, &defaults));
        }
    }
    include.sort();
    include.dedup();
    let exclude = build_exclude_globs(
        scope,
        &include,
        options,
        &regex_matched_rels,
        visible_files,
        compiler,
    )?;
    Ok((include, exclude))
}

pub(super) struct MatchScope<'a> {
    pub(super) root: &'a Path,
    pub(super) effective_root_dir: &'a Path,
    pub(super) effective_roots: &'a [PathBuf],
}

fn regex_matched_files(
    root: &Path,
    effective_roots: &[PathBuf],
    patterns: &[String],
    visible_files: Option<&PathSet>,
    compiler: &mut JestPatterns,
) -> Result<Vec<(String, String)>> {
    if patterns.is_empty() {
        return Ok(Vec::new());
    }
    let regexes = patterns
        .iter()
        .filter_map(|pattern| compiler.compile("testRegex", pattern, pattern))
        .collect::<Vec<_>>();
    let Some(visible_files) = visible_files else {
        return Ok(Vec::new());
    };
    let mut matched = visible_files
        .iter()
        .filter(|path| effective_roots.iter().any(|dir| path.starts_with(dir)))
        .filter(|path| {
            let full = slash_path(path);
            regexes.iter().any(|regex| regex.find(&full).is_some())
        })
        .map(|path| {
            let rel = relative_slash_path(root, path);
            let glob = literal_path_glob(&rel);
            (rel, glob)
        })
        .collect::<Vec<_>>();
    matched.sort();
    matched.dedup();
    Ok(matched)
}

fn build_exclude_globs(
    scope: MatchScope<'_>,
    include: &[String],
    options: &JestRawOptions,
    regex_matched_rels: &BTreeSet<String>,
    visible_files: Option<&PathSet>,
    compiler: &mut JestPatterns,
) -> Result<Vec<String>> {
    let default_ignores = std::iter::once("/node_modules/".to_string());
    let ignores = options
        .test_path_ignore_patterns
        .as_deref()
        .map_or_else(|| default_ignores.collect::<Vec<_>>(), ToOwned::to_owned);
    let escaped_root_dir = regex::escape(&slash_path(scope.effective_root_dir));
    let regexes = ignores
        .iter()
        .filter_map(|p| {
            compiler.compile(
                "testPathIgnorePatterns",
                p,
                &p.replace("<rootDir>", &escaped_root_dir),
            )
        })
        .collect::<Vec<_>>();
    let dynamic = options.test_match_has_dynamic || options.test_regex_has_dynamic;
    let ordered_test_match = compile_ordered_test_match(
        scope.effective_root_dir,
        options.test_match.as_deref(),
        dynamic || options.widen_for_plan || options.callback_defaults,
        &mut compiler.warnings,
        &compiler.path,
    );
    let Some(visible_files) = visible_files else {
        return Ok(Vec::new());
    };
    let include_set = build_globset(include)?;
    let mut excluded = visible_files
        .iter()
        .filter_map(|path| {
            let rel = relative_slash_path(scope.root, path);
            if !include_set.is_match(&rel) {
                return None;
            }
            // Anchored testMatch paths stay relative to rootDir. Jest only
            // discovers matches inside roots, even when no ignores are set.
            if !scope
                .effective_roots
                .iter()
                .any(|dir| path.starts_with(dir))
            {
                return Some(literal_path_glob(&rel));
            }
            let full = slash_path(path);
            if let Some(ordered) = ordered_test_match.as_ref() {
                if !regex_matched_rels.contains(&rel) && !ordered.is_match(&full) {
                    return Some(literal_path_glob(&rel));
                }
            }
            regexes
                .iter()
                .any(|regex| regex.find(&full).is_some())
                .then(|| literal_path_glob(&rel))
        })
        .collect::<Vec<_>>();
    excluded.sort();
    excluded.dedup();
    Ok(excluded)
}
