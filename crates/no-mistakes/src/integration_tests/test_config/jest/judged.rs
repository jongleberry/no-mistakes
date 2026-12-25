//! The matchers and setup files of a Jest project as rules judge them. A test plan widens
//! what it cannot read, and a rule would then check files that Jest never runs.

use super::matchers::{build_match_globs, JestPatterns};
use super::materialize::{
    normalize_and_resolve_setup, resolve_effective_root_dir, MaterializeContext,
};
use super::project_paths::resolve_roots;
use super::test_match::{is_supported_positive, normalize_pattern};
use super::JestRawOptions;
use crate::codebase::ts_resolver::ImportResolution;
use crate::integration_tests::types::{JestMatchers, UnreadJestOption};
use anyhow::Result;
use std::path::Path;

pub(super) fn judged(
    ctx: &MaterializeContext<'_>,
    mut options: JestRawOptions,
    resolver: &dyn ImportResolution,
) -> Result<JestMatchers> {
    let root_dir = resolve_effective_root_dir(ctx.config_dir, options.root_dir.as_deref());
    let root_dir_unread = options.unread.iter().any(|option| option.key == "rootDir");
    let mut judged = JestMatchers {
        folder: (!root_dir_unread).then(|| root_dir.clone()),
        ..JestMatchers::default()
    };
    let unread_setups = read_setups(ctx, &options, &root_dir, resolver, &mut judged);
    let is_anchored = [&options.test_match, &options.test_regex]
        .into_iter()
        .flatten()
        .flatten()
        .any(|text| text.contains("<rootDir>"))
        || options
            .roots
            .iter()
            .flatten()
            .any(|folder| !Path::new(folder).is_absolute());
    let is_written = |patterns: &Option<Vec<String>>| patterns.iter().flatten().next().is_some();
    judged.names_tests = is_written(&options.test_match) || is_written(&options.test_regex);
    if root_dir_unread && (judged.setups_unread || is_anchored) {
        // Neither its tests nor their setup files are known, so none are judged.
        judged.unread = options.unread;
    } else {
        options.unread.retain(|option| option.key != "rootDir");
        read_matchers(ctx, options, &root_dir, &mut judged)?;
    }
    judged.unread.extend(unread_setups);
    Ok(judged)
}

fn read_setups(
    ctx: &MaterializeContext<'_>,
    options: &JestRawOptions,
    root_dir: &Path,
    resolver: &dyn ImportResolution,
    judged: &mut JestMatchers,
) -> Vec<UnreadJestOption> {
    let mut unread = Vec::new();
    for setup in &options.setup_files {
        let Some(specifier) = &setup.specifier else {
            unread.push(UnreadJestOption {
                key: setup.field.as_str(),
                path: setup.declaration_path.clone(),
                line: setup.declaration_line,
            });
            continue;
        };
        // Jest resolves a relative file from `rootDir`, unless the config names its own folder.
        let from_root_dir = setup.resolution_base.as_os_str().is_empty();
        let is_relative = specifier.starts_with('.') || specifier.contains("<rootDir>");
        if judged.folder.is_none() && from_root_dir && is_relative {
            judged.setups_unread = true;
            continue;
        }
        let mut setup = setup.clone();
        let base = if from_root_dir {
            root_dir.to_path_buf()
        } else {
            setup.resolution_base.clone()
        };
        normalize_and_resolve_setup(&mut setup, &base, ctx.root, resolver);
        judged.setup_files.extend(setup.resolved_path);
    }
    judged.setups_unread |= !unread.is_empty();
    unread
}

fn read_matchers(
    ctx: &MaterializeContext<'_>,
    options: JestRawOptions,
    root_dir: &Path,
    judged: &mut JestMatchers,
) -> Result<()> {
    let mut unread = options.unread;
    let mut readable = JestRawOptions {
        test_match: options.test_match,
        test_regex: options.test_regex,
        test_path_ignore_patterns: options.test_path_ignore_patterns,
        ..JestRawOptions::default()
    };
    let is_negated = |pattern: &String| pattern.starts_with('!') && !pattern.starts_with("!(");
    if let Some(patterns) = &mut readable.test_match {
        for pattern in patterns.iter_mut() {
            *pattern = normalize_pattern(pattern);
        }
        let written = patterns.len();
        patterns.retain(|pattern| is_negated(pattern) || is_supported_positive(root_dir, pattern));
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
    if !unread.is_empty() && readable.test_match.is_none() && readable.test_regex.is_none() {
        // The default patterns do not apply next to a matcher, read or not.
        readable.test_match = Some(Vec::new());
    }
    // Without `<rootDir>`, patterns such as `**/*.check.ts` can name tests anywhere. The
    // default names stay in the config's own folder: other configs have tests with them too.
    let has_matcher = judged.names_tests || !unread.is_empty();
    let base = match &judged.folder {
        Some(folder) => folder.clone(),
        None if has_matcher => ctx.root.to_path_buf(),
        None => resolve_effective_root_dir(ctx.config_dir, None),
    };
    let roots = if options.roots_unread && has_matcher {
        vec![ctx.root.to_path_buf()]
    } else {
        resolve_roots(ctx.root, &base, options.roots.as_deref())
    };
    if roots.iter().any(|folder| !folder.starts_with(&base)) {
        judged.folder = None;
    }
    let mut compiler = JestPatterns {
        path: ctx.root.join(ctx.raw_config),
        warnings: Vec::new(),
    };
    let globs = build_match_globs(
        ctx.root,
        &base,
        &roots,
        &readable,
        ctx.visible_files,
        &mut compiler,
    )?;
    (judged.include, judged.exclude) = globs;
    judged.unread = unread;
    Ok(())
}
