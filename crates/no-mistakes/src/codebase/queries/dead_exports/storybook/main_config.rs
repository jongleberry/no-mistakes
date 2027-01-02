use super::ast::{collect_bindings, default_export_object};
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::{relative_slash_path, unwrap_ts_wrappers};
use crate::integration_tests::test_config::shared::{self, PropertyLookup};
use crate::integration_tests::test_config::vitest::patterns::escape_literal;
use no_mistakes_playwright::playwright_config::DeviceNames;
use oxc_ast::ast::{Expression, Program};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

const DEFAULT_FILES: &str = "**/*.stories.{js,jsx,mjs,ts,tsx}";

pub(super) fn extract_stories(
    program: &Program<'_>,
    source: &str,
    dir: &Path,
    root: &Path,
) -> (Vec<String>, bool) {
    let (bindings, written) = collect_bindings(program);
    let Some(object) = default_export_object(program, &bindings, &written, true) else {
        return (vec![], true);
    };
    let devices = DeviceNames::default();
    let PropertyLookup::Value(stories) =
        shared::property_lookup_literal_deep(object, "stories", &bindings, &written, &devices)
    else {
        return (vec![], true);
    };
    let resolve = |expr| unwrap_ts_wrappers(shared::expression_value(expr, &bindings));
    let Expression::ArrayExpression(list) = resolve(stories) else {
        return (vec![], true);
    };
    let mut globs = Vec::new();
    let mut incomplete = false;
    for element in &list.elements {
        let Some(expr) = element.as_expression() else {
            incomplete = true;
            continue;
        };
        if let Some(glob) = entry_pattern(expr, source, &bindings, &written, dir, root) {
            globs.push(glob);
        } else {
            incomplete = true;
        }
    }
    (globs, incomplete)
}

fn entry_pattern(
    expr: &Expression<'_>,
    source: &str,
    bindings: &BTreeMap<String, &Expression<'_>>,
    written: &BTreeSet<String>,
    dir: &Path,
    root: &Path,
) -> Option<String> {
    let resolve = |e| unwrap_ts_wrappers(shared::expression_value(e, bindings));
    let value = resolve(expr);
    let devices = DeviceNames::default();
    let glob = if let Expression::ObjectExpression(object) = value {
        let PropertyLookup::Value(dir_expr) =
            shared::property_lookup_literal_deep(object, "directory", bindings, written, &devices)
        else {
            return None;
        };
        let directory = shared::optional_string(resolve(dir_expr), source)?;
        let files = match shared::property_lookup_literal_deep(
            object, "files", bindings, written, &devices,
        ) {
            PropertyLookup::Missing => DEFAULT_FILES.to_owned(),
            PropertyLookup::Value(files) => shared::optional_string(resolve(files), source)?,
            PropertyLookup::Invalidated { .. } | PropertyLookup::OpaqueSpread { .. } => {
                return None;
            }
        };
        literal_directory(root, &normalize_path(&dir.join(directory)), &files)?
    } else {
        let raw = shared::optional_string(value, source)?;
        string_pattern(root, dir, &raw)?
    };
    let glob = expand_at_extglobs(&glob)?;
    if no_mistakes_ts_facts::glob_braces::has_extglob(&glob) {
        return None;
    }
    super::build_story_globset(std::slice::from_ref(&glob)).ok()?;
    Some(glob)
}

fn expand_at_extglobs(input: &str) -> Option<String> {
    let mut glob = input.to_owned();
    while let Some(start) = glob.rfind("@(") {
        let tail = &glob[start + 2..];
        let end = tail.find(')')?;
        let inner = &tail[..end];
        if inner.contains('(') {
            return None;
        }
        let replacement = format!("{{{}}}", inner.replace('|', ","));
        glob.replace_range(start..=(start + 2 + end), &replacement);
    }
    Some(glob)
}

fn literal_directory(root: &Path, dir: &Path, files: &str) -> Option<String> {
    dir.strip_prefix(root).ok()?;
    let prefix = escape_literal(&relative_slash_path(root, dir));
    let files = no_mistakes_rule_kernel::paths::without_dot_slash(files);
    if prefix.is_empty() {
        Some(files.to_owned())
    } else {
        Some(format!("{prefix}/{files}"))
    }
}

fn string_pattern(root: &Path, mut dir: &Path, glob: &str) -> Option<String> {
    let has_glob_meta = glob.contains(['*', '?', '[', '{', '(']);
    let trailing_slash = glob.ends_with('/') || glob.ends_with('\\');
    let resolved = normalize_path(&dir.join(glob));
    if (!has_glob_meta && trailing_slash)
        || (!glob.contains(['*', '?'])
            && std::fs::symlink_metadata(&resolved).is_ok_and(|meta| meta.is_dir()))
    {
        return literal_directory(root, &resolved, DEFAULT_FILES);
    }
    let pattern = normalize_path(Path::new(glob));
    if pattern.is_absolute() {
        pattern.strip_prefix(root).ok()?;
        return Some(relative_slash_path(root, &pattern));
    }
    let mut suffix = pattern.as_path();
    while let Ok(rest) = suffix.strip_prefix("..") {
        dir = dir.parent()?;
        suffix = rest;
    }
    literal_directory(
        root,
        dir,
        &no_mistakes_invocation::RepoPath::slash_os_display(suffix),
    )
}
