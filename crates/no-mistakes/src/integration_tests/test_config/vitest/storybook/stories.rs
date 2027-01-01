use super::shared::{self, PropertyLookup};
use crate::codebase::{
    ts_resolver::normalize_path,
    ts_source::{relative_slash_path, unwrap_ts_wrappers},
};
use oxc_ast::ast::{Expression, Program};
use std::path::Path;

const DEFAULT_FILES: &str = "**/*.stories.{js,jsx,mjs,ts,tsx}";

pub(super) fn patterns(
    program: &Program<'_>,
    source: &str,
    dir: &Path,
    root: &Path,
) -> (Vec<String>, bool) {
    let initial = shared::top_level_object_bindings(program);
    let written =
        crate::integration_tests::test_config::shared_project_arrays::written_binding_names(
            program, &initial,
        );
    let mut bindings = initial.clone();
    bindings.retain(|name, _| !written.contains(name));
    let Some(stories) = shared::default_export_object(program, &bindings)
        .and_then(|object| shared::property_expression_deep(object, "stories", &bindings))
    else {
        return (vec![], true);
    };
    let resolve = |expr| unwrap_ts_wrappers(shared::expression_value(expr, &bindings));
    // Recover only the list initializer. Its entries must still resolve
    // through stable bindings, and later writes make the list incomplete.
    let mutated = matches!(resolve(stories), Expression::Identifier(_));
    let Expression::ArrayExpression(list) =
        unwrap_ts_wrappers(shared::expression_value(stories, &initial))
    else {
        return (vec![], true);
    };
    let string = |expr| shared::optional_string(resolve(expr), source);
    let pattern = |expr| {
        let value = resolve(expr);
        let glob = if let Expression::ObjectExpression(object) = value {
            let directory = string(shared::property_expression_deep(
                object,
                "directory",
                &bindings,
            )?)?;
            let files =
                match shared::property_lookup_deep(object, "files", &bindings, &Default::default())
                {
                    PropertyLookup::Missing => DEFAULT_FILES.to_owned(),
                    PropertyLookup::Value(files) => string(files)?,
                    _ => return None,
                };
            // The directory is a literal path. Only `files` is a glob.
            literal_directory(root, &normalize_path(&dir.join(directory)), &files)?
        } else {
            let glob = string(value)?;
            string_pattern(root, dir, &glob)?
        };
        // Storybook's generated filename pattern ends in .@(js|jsx|ts|tsx).
        let glob = if let Some((stem, suffix)) = glob.rsplit_once(".@(") {
            format!("{stem}.{{{}}}", suffix.strip_suffix(')')?.replace('|', ","))
        } else {
            glob
        };
        if no_mistakes_ts_facts::glob_braces::has_extglob(&glob) {
            return None;
        }
        crate::integration_tests::project_config::build_globset(std::slice::from_ref(&glob))
            .ok()?;
        Some(glob)
    };
    let globs: Vec<_> = list
        .elements
        .iter()
        .filter_map(|item| pattern(item.as_expression()?))
        .collect();
    let incomplete = globs.len() != list.elements.len();
    (globs, incomplete || mutated)
}

fn literal_directory(root: &Path, dir: &Path, files: &str) -> Option<String> {
    dir.strip_prefix(root).ok()?;
    let prefix = super::super::patterns::escape_literal(&relative_slash_path(root, dir));
    if prefix.is_empty() {
        return Some(files.to_owned());
    }
    let files = no_mistakes_rule_kernel::paths::without_dot_slash(files);
    Some(format!("{prefix}/{files}"))
}

fn string_pattern(root: &Path, mut dir: &Path, glob: &str) -> Option<String> {
    let mut pattern = normalize_path(Path::new(glob));
    if !glob.contains(['*', '?', '[', '{', '(']) && Path::new(glob).extension().is_none() {
        pattern.push(DEFAULT_FILES);
    }
    if pattern.is_absolute() {
        pattern.strip_prefix(root).ok()?;
        return Some(relative_slash_path(root, &pattern));
    }
    // Only the surviving config directory is literal. Preserve glob syntax
    // even if the author names a directory that matches the config path.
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

#[cfg(test)]
mod tests;
