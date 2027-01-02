//! Reads the `root` of a config: a literal, or a path built from the config's own folder.
use super::super::ImportBinding;
use super::pattern_arrays::resolve_element_string;
use super::Ctx;
use crate::codebase::ts_resolver::normalize_path;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, NewExpression};
use std::path::PathBuf;

/// The root, or `Err` when the value is not proven. `None` is the config's own folder.
pub(in crate::integration_tests::test_config::vitest) fn config_root(
    value: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
) -> Result<Option<PathBuf>, ()> {
    if is_undefined(value, ctx) {
        return Ok(None);
    }
    if let Some(literal) = resolve_element_string(value, ctx) {
        return Ok(Some(PathBuf::from(literal)));
    }
    static_path(value, ctx, ctx.bindings.len())
        .map(Some)
        .ok_or(())
}

pub(in crate::integration_tests::test_config::vitest) fn is_undefined(
    value: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
) -> bool {
    matches!(unwrap_ts_wrappers(value), Expression::Identifier(name)
        if name.name == "undefined" && is_global("undefined", ctx))
}

pub(super) fn is_global(name: &str, ctx: &Ctx<'_, '_>) -> bool {
    !ctx.bindings.contains_key(name)
        && !ctx.imports.contains_key(name)
        && !ctx.functions.contains_key(name)
        && !ctx.reassigned.contains(name)
}

mod cwd;
pub(super) use cwd::cwd_path;

/// An absolute path that Node's `path` and `url` functions build from this file.
fn static_path(value: &Expression<'_>, ctx: &Ctx<'_, '_>, names_left: usize) -> Option<PathBuf> {
    let folder = || ctx.path.parent().map(PathBuf::from);
    match unwrap_ts_wrappers(value) {
        Expression::Identifier(name) if name.name == "__dirname" && is_global("__dirname", ctx) => {
            folder()
        }
        Expression::Identifier(name) => {
            let name = name.name.as_str();
            let bound = ctx.bindings.get(name).copied()?;
            if names_left == 0 || ctx.reassigned.contains(name) {
                return None;
            }
            static_path(bound, ctx, names_left - 1)
        }
        // Storybook's generated ESM config falls back to the file URL when
        // __dirname is absent. Both branches must denote the same folder.
        Expression::ConditionalExpression(choice)
            if choice.consequent.is_specific_id("__dirname") && is_global("__dirname", ctx) =>
        {
            let alternate = static_path(&choice.alternate, ctx, names_left)?;
            folder().filter(|dir| *dir == alternate)
        }
        Expression::StaticMemberExpression(member)
            if member.property.name == "dirname" && is_import_meta(&member.object) =>
        {
            folder()
        }
        Expression::StaticMemberExpression(member) if member.property.name == "pathname" => {
            let Expression::NewExpression(url) = unwrap_ts_wrappers(&member.object) else {
                return None;
            };
            file_url(url, ctx)
        }
        Expression::CallExpression(call) => called_path(call, ctx, names_left),
        _ => None,
    }
}

fn called_path(call: &CallExpression<'_>, ctx: &Ctx<'_, '_>, names_left: usize) -> Option<PathBuf> {
    let (module, function) = node_function(&call.callee, ctx)?;
    let (first, rest) = call.arguments.split_first()?;
    let first = first.as_expression()?;
    match (module, function) {
        ("path", "resolve" | "join") => {
            let mut path = static_path(first, ctx, names_left)?;
            for segment in rest {
                let segment = resolve_element_string(segment.as_expression()?, ctx)?;
                // `join` keeps a leading slash inside the folder; `resolve` starts over.
                path.push(if function == "join" {
                    segment.trim_start_matches('/')
                } else {
                    segment.as_str()
                });
            }
            Some(normalize_path(&path))
        }
        ("path", "dirname") if rest.is_empty() => static_path(first, ctx, names_left)?
            .parent()
            .map(PathBuf::from),
        ("url", "fileURLToPath") if rest.is_empty() => match unwrap_ts_wrappers(first) {
            Expression::NewExpression(url) => file_url(url, ctx),
            url if is_import_meta_url(url) => Some(ctx.path.to_path_buf()),
            _ => None,
        },
        _ => None,
    }
}

/// `new URL('./client', import.meta.url)`, without URL syntax that is no plain path.
fn file_url(url: &NewExpression<'_>, ctx: &Ctx<'_, '_>) -> Option<PathBuf> {
    let [target, base] = url.arguments.as_slice() else {
        return None;
    };
    let is_url = matches!(&url.callee, Expression::Identifier(name)
        if name.name == "URL" && is_global("URL", ctx));
    if !is_url || !base.as_expression().is_some_and(is_import_meta_url) {
        return None;
    }
    let target = target
        .as_expression()
        .and_then(|target| resolve_element_string(target, ctx))?;
    if target.contains([':', '?', '#', '%', '\\']) || target.starts_with("//") {
        return None;
    }
    Some(normalize_path(&ctx.path.parent()?.join(target)))
}

/// The module an import names, without the optional `node:`.
pub(in super::super) fn node_module(import: &ImportBinding) -> &str {
    let source = import.source.as_str();
    source.strip_prefix("node:").unwrap_or(source)
}

/// The function of Node's `path` or `url` module that a callee names.
pub(in crate::integration_tests::test_config::vitest) fn node_function<'a>(
    callee: &'a Expression<'_>,
    ctx: &'a Ctx<'_, '_>,
) -> Option<(&'a str, &'a str)> {
    let module = |import: &'a ImportBinding| {
        Some(node_module(import)).filter(|name| matches!(*name, "path" | "url"))
    };
    match callee {
        Expression::Identifier(name) => {
            let import = ctx.imports.get(name.name.as_str())?;
            Some((module(import)?, import.imported.as_str()))
        }
        Expression::StaticMemberExpression(member) => {
            let Expression::Identifier(object) = &member.object else {
                return None;
            };
            let import = ctx.imports.get(object.name.as_str())?;
            matches!(import.imported.as_str(), "default" | "*")
                .then_some((module(import)?, member.property.name.as_str()))
        }
        _ => None,
    }
}

fn is_import_meta(value: &Expression<'_>) -> bool {
    matches!(value, Expression::ImportMeta(_))
}

fn is_import_meta_url(value: &Expression<'_>) -> bool {
    matches!(unwrap_ts_wrappers(value), Expression::StaticMemberExpression(member)
        if member.property.name == "url" && is_import_meta(&member.object))
}

// Keep the dynamic setup diagnostic, but use config-relative paths to
// rule out unrelated changes even when the project root is unknown.
pub(super) fn setup_candidates(
    value: &Expression<'_>,
    ctx: &Ctx<'_, '_>,
) -> std::collections::BTreeSet<String> {
    static_path(value, ctx, ctx.bindings.len())
        .as_deref()
        .map(crate::integration_tests::test_config::jest::mapper::slash_path)
        .into_iter()
        .collect()
}
