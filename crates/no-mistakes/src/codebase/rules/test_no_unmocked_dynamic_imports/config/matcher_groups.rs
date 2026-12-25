//! Per-group matcher anchoring for one Jest config: the top-level object and
//! each inline project of its `projects` array read `<rootDir>` against a
//! different folder.

use super::discovery::{extract_property_strings, extract_test_property_strings};
use crate::integration_tests::test_config::jest::root_dir::{
    resolve_effective_root_dir, JestConfigReading, RootDirReading,
};
use no_mistakes_rules_testing::test_no_unmocked_dynamic_imports::paths::{
    normalize_matcher_patterns, resolve_setup_file,
};
use std::path::{Path, PathBuf};

/// One group of patterns that share a `<rootDir>` base: the inline object's
/// text and the folder its `<rootDir>` means.
pub(super) struct InlineGroup {
    pub text: String,
    pub base: PathBuf,
}

/// The pattern groups of one config: the top-level source with the inline
/// project objects blanked out, its base, and one group per inline project.
pub(super) struct MatcherGroups {
    pub top_source: String,
    pub top_base: PathBuf,
    pub inline: Vec<InlineGroup>,
}

/// One flat group at the config file's folder: the extraction Vitest and
/// Playwright configs use, unchanged, because `<rootDir>` is a Jest token.
pub(super) fn flat_groups(config_path: &Path, source: &str, root: &Path) -> MatcherGroups {
    MatcherGroups {
        top_source: source.to_string(),
        top_base: config_path.parent().unwrap_or(root).to_path_buf(),
        inline: Vec::new(),
    }
}

/// The groups of one config, from the reading its single parse produced.
/// JSON configs are data: inline reading needs the module's object structure,
/// so a JSON config is one top-level group and its inline projects read with
/// the top-level base, as before.
pub(super) fn matcher_groups(
    config_path: &Path,
    source: &str,
    root: &Path,
    reading: &JestConfigReading,
) -> MatcherGroups {
    let config_dir = config_path.parent().unwrap_or(root);
    let top_base = match &reading.root_dir {
        RootDirReading::Literal(root_dir) => resolve_effective_root_dir(config_dir, Some(root_dir)),
        _ => config_dir.to_path_buf(),
    };
    if reading.inline_projects.is_empty() {
        return MatcherGroups {
            top_source: source.to_string(),
            top_base,
            inline: Vec::new(),
        };
    }
    let mut top_source = source.as_bytes().to_vec();
    let mut inline = Vec::new();
    for project in &reading.inline_projects {
        inline.push(InlineGroup {
            text: source[project.start..project.end].to_string(),
            base: inline_base(&project.root_dir, config_dir),
        });
        for byte in top_source[project.start..project.end].iter_mut() {
            *byte = b' ';
        }
    }
    MatcherGroups {
        top_source: String::from_utf8_lossy(&top_source).into_owned(),
        top_base,
        inline,
    }
}

/// The folder an inline project's `<rootDir>` means: the config file's folder
/// when the project writes no `rootDir`, and the literal resolved against it
/// otherwise, with `<rootDir>` in the value read as the config file's folder
/// the way the test planner reads it. A plain relative value resolves against
/// the config file's folder.
fn inline_base(reading: &RootDirReading, config_dir: &Path) -> PathBuf {
    match reading {
        RootDirReading::Literal(raw) => {
            let expanded =
                crate::integration_tests::test_config::jest::mapper::expand_root_dir_in_value(
                    raw, config_dir,
                );
            resolve_effective_root_dir(config_dir, Some(&expanded))
        }
        _ => config_dir.to_path_buf(),
    }
}

/// The anchored matchers of one property across the config's groups. Top-level
/// `<rootDir>` patterns drop out when the top-level `rootDir` is unreadable;
/// an inline project in that state makes the whole config unusable, so the
/// inline groups never extract in a dropped state.
pub(super) fn anchored_patterns(
    root: &Path,
    groups: &MatcherGroups,
    drop_root_dir: bool,
    extract: impl Fn(&str) -> Vec<String>,
) -> Vec<String> {
    let mut out = normalize_matcher_patterns(
        root,
        &groups.top_base,
        super::root_dir::keep_readable(extract(&groups.top_source), drop_root_dir),
    );
    for inline in &groups.inline {
        out.extend(normalize_matcher_patterns(
            root,
            &inline.base,
            extract(&inline.text),
        ));
    }
    out
}

/// The resolved setup paths across the config's groups, before the caller's
/// visibility filtering.
pub(super) fn anchored_setup_paths(groups: &MatcherGroups, drop_root_dir: bool) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for setup in super::root_dir::keep_readable(setup_strings(&groups.top_source), drop_root_dir) {
        out.push(resolve_setup(&groups.top_base, &setup));
    }
    for inline in &groups.inline {
        for setup in setup_strings(&inline.text) {
            out.push(resolve_setup(&inline.base, &setup));
        }
    }
    out
}

fn setup_strings(source: &str) -> Vec<String> {
    let mut setups = extract_test_property_strings(source, "setupFiles");
    setups.extend(extract_property_strings(source, "setupFiles"));
    setups.extend(extract_property_strings(source, "setupFilesAfterEnv"));
    setups
}

fn resolve_setup(base: &Path, setup: &str) -> PathBuf {
    crate::codebase::ts_resolver::normalize_path(&resolve_setup_file(base, setup))
}
