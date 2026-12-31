use super::super::patterns;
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
    let all = shared::top_level_object_bindings(program);
    let written =
        crate::integration_tests::test_config::shared_project_arrays::written_binding_names(
            program, &all,
        );
    let mut bindings = all.clone();
    bindings.retain(|name, _| !written.contains(name));
    let Some(mut stories) = shared::default_export_object(program, &bindings)
        .and_then(|object| shared::property_expression_deep(object, "stories", &bindings))
    else {
        return (vec![], true);
    };
    // A list changed after its creation keeps its literal entries, but the
    // later writes are unread.
    let mut mutated = false;
    if let Expression::Identifier(id) = unwrap_ts_wrappers(stories) {
        if let (true, Some(initial)) = (
            written.contains(id.name.as_str()),
            all.get(id.name.as_str()),
        ) {
            stories = initial;
            mutated = true;
        }
    }
    let resolve = |expr| unwrap_ts_wrappers(shared::expression_value(expr, &bindings));
    let Expression::ArrayExpression(list) = resolve(stories) else {
        return (vec![], true);
    };
    let string = |expr| shared::optional_string(resolve(expr), source);
    let pattern = |expr| {
        let value = resolve(expr);
        let authored = if let Expression::ObjectExpression(object) = value {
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
            format!("{directory}/{files}")
        } else {
            let mut glob = string(value)?;
            if !glob.contains(['*', '?', '[', '{', '(']) && Path::new(&glob).extension().is_none() {
                glob = format!("{glob}/{DEFAULT_FILES}");
            }
            glob
        };
        let glob = from_root(&authored, dir, root)?;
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

// The config directory is a literal path; only the authored pattern is a glob.
fn from_root(authored: &str, dir: &Path, root: &Path) -> Option<String> {
    if Path::new(authored).is_absolute() {
        let path = normalize_path(Path::new(authored));
        path.strip_prefix(root).ok()?;
        return Some(relative_slash_path(root, &path));
    }
    let relative = relative_slash_path(root, dir);
    let mut parts: Vec<String> = relative
        .split('/')
        .filter(|part| !part.is_empty() && *part != ".")
        .map(patterns::escape_literal)
        .collect();
    for part in authored.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part.to_owned()),
        }
    }
    Some(parts.join("/"))
}
