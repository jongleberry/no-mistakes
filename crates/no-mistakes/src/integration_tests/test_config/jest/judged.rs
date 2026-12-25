//! The matchers of a Jest project as rules judge them. A test plan widens what it cannot
//! read, and a rule would then check files that Jest never runs.

use super::matchers::{build_match_globs, JestPatterns};
use super::materialize::MaterializeContext;
use super::project_paths::resolve_roots;
use super::test_match::is_supported_positive;
use super::JestRawOptions;
use crate::integration_tests::types::{JestMatchers, UnreadJestOption};
use anyhow::Result;
use std::path::Path;

pub(super) fn judged(
    ctx: &MaterializeContext<'_>,
    options: &JestRawOptions,
    effective_root_dir: &Path,
) -> Result<JestMatchers> {
    let mut unread = options.unread.clone();
    let root_dir_unread = unread.iter().any(|option| option.key == "rootDir");
    let folder = (!root_dir_unread).then(|| effective_root_dir.to_path_buf());
    if root_dir_unread && uses_root_dir(options) {
        // Neither its tests nor their setup files are known, so none are judged.
        return Ok(JestMatchers {
            names_tests: true,
            folder,
            unread,
            ..JestMatchers::default()
        });
    }
    unread.retain(|option| option.key != "rootDir");
    let mut readable = JestRawOptions {
        test_match: options.test_match.clone(),
        test_regex: options.test_regex.clone(),
        test_path_ignore_patterns: options.test_path_ignore_patterns.clone(),
        ..JestRawOptions::default()
    };
    let is_negated = |pattern: &String| pattern.starts_with('!') && !pattern.starts_with("!(");
    if let Some(patterns) = &mut readable.test_match {
        let written = patterns.len();
        patterns.retain(|pattern| {
            is_negated(pattern) || is_supported_positive(effective_root_dir, pattern)
        });
        if patterns.len() < written && unread.iter().all(|option| option.key != "testMatch") {
            unread.push(UnreadJestOption {
                key: "testMatch",
                path: ctx.root.join(ctx.raw_config),
                line: 1,
            });
        }
        // Without a readable pattern, negated ones alone would name every file.
        if !unread.is_empty() && patterns.iter().all(is_negated) {
            patterns.clear();
        }
    }
    // Without `<rootDir>`, patterns such as `**/*.check.ts` can name tests anywhere.
    let base = folder.as_deref().unwrap_or(ctx.root);
    let roots = resolve_roots(ctx.root, base, options.roots.as_deref());
    let mut compiler = JestPatterns {
        path: ctx.root.join(ctx.raw_config),
        warnings: Vec::new(),
    };
    if !unread.is_empty() && readable.test_match.is_none() && readable.test_regex.is_none() {
        // The default patterns do not apply next to a matcher, read or not.
        readable.test_match = Some(Vec::new());
    }
    let (include, exclude) = build_match_globs(
        ctx.root,
        base,
        &roots,
        &readable,
        ctx.visible_files,
        &mut compiler,
    )?;
    let is_written = [&readable.test_match, &readable.test_regex]
        .into_iter()
        .flatten()
        .any(|patterns| !patterns.is_empty());
    let is_open = options.test_match_has_dynamic || options.test_regex_has_dynamic;
    Ok(JestMatchers {
        include,
        exclude,
        names_tests: is_written || (unread.is_empty() && !is_open && !root_dir_unread),
        folder,
        unread,
    })
}

fn uses_root_dir(options: &JestRawOptions) -> bool {
    // Jest resolves a relative setup file from `rootDir` too.
    options
        .setup_files
        .iter()
        .filter_map(|setup| setup.specifier.as_ref())
        .any(|text| text.starts_with('.') || text.contains("<rootDir>"))
        || [&options.test_match, &options.test_regex, &options.roots]
            .into_iter()
            .flatten()
            .flatten()
            .any(|text| text.contains("<rootDir>"))
}
