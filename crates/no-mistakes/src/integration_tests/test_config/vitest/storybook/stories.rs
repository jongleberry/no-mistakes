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
    let mut bindings = shared::top_level_object_bindings(program);
    let written =
        crate::integration_tests::test_config::shared_project_arrays::written_binding_names(
            program, &bindings,
        );
    bindings.retain(|name, _| !written.contains(name));
    let Some(stories) = shared::default_export_object(program, &bindings)
        .and_then(|object| shared::property_expression_deep(object, "stories", &bindings))
    else {
        return (vec![], true);
    };
    let resolve = |expr| unwrap_ts_wrappers(shared::expression_value(expr, &bindings));
    let Expression::ArrayExpression(list) = resolve(stories) else {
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
            let directory = normalize_path(&dir.join(directory));
            directory.strip_prefix(root).ok()?;
            let directory =
                super::super::patterns::escape_literal(&relative_slash_path(root, &directory));
            if directory.is_empty() {
                files
            } else {
                let files = no_mistakes_rule_kernel::paths::without_dot_slash(&files);
                format!("{directory}/{files}")
            }
        } else {
            let glob = string(value)?;
            let mut path = dir.join(&glob);
            if !glob.contains(['*', '?', '[', '{', '(']) && path.extension().is_none() {
                path.push(DEFAULT_FILES);
            }
            let path = normalize_path(&path);
            path.strip_prefix(root).ok()?;
            relative_slash_path(root, &path)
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
    (globs, incomplete)
}

#[cfg(test)]
mod tests;
