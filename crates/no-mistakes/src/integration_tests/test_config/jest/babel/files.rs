//! Babel resolves each local descriptor from the file that declared it.
//! No plugin or preset is executed, and package names are left to Babel.
use super::{
    read_request_source, transforms, with_program, MaterializeContext, Path, PathBuf, Value,
};
use crate::integration_tests::{runner_config::cached_sources, test_config::shared};
use std::collections::BTreeSet;

/// Each directory may consult the same root or extended config.
#[derive(Default)]
pub(super) struct Configs(std::collections::HashMap<PathBuf, Option<Value>>);

impl Configs {
    pub(super) fn options(&mut self, ctx: &MaterializeContext<'_>, path: &Path) -> Option<&Value> {
        self.0
            .entry(path.to_owned())
            .or_insert_with(|| read_options(ctx, path, &mut BTreeSet::new()))
            .as_ref()
    }
}

fn read_options(
    ctx: &MaterializeContext<'_>,
    path: &Path,
    seen: &mut BTreeSet<PathBuf>,
) -> Option<Value> {
    if seen.len() >= 32 || !seen.insert(path.to_owned()) {
        return None;
    }
    if path.ends_with("package.json") {
        if let Some(sources) = cached_sources() {
            return sources.parse_json_path(path).ok()?.get("babel").cloned();
        }
        return serde_json::from_str::<Value>(&read_request_source(path).ok()?)
            .ok()?
            .get("babel")
            .cloned();
    }
    let source = read_request_source(path).ok()?;
    if path.ends_with(".babelrc") || path.extension().is_some_and(|ext| ext == "json") {
        return jsonc_parser::parse_to_serde_value(&source, &Default::default()).ok()?;
    }
    with_program(path, &source, |program, source| {
        let bindings = shared::top_level_object_bindings(program);
        let Some(object) = shared::default_export_object(program, &bindings) else {
            let module = super::super::ast::exported_module(program, path, ctx.resolver)?;
            return module
                .starts_with(ctx.root)
                .then(|| read_options(ctx, &module, seen))
                .flatten();
        };
        let scope = super::super::ast::Scope::new(program, path, ctx.resolver, seen);
        Some(transforms::object_literal(
            object,
            &bindings,
            source,
            path,
            0,
            &mut |expr| {
                let (module, name) = scope.resolve_local_import_with_bindings(expr, &bindings)?;
                if name != "default" || !module.starts_with(ctx.root) {
                    return None;
                }
                read_options(ctx, &module, seen)
            },
        ))
    })
    .ok()?
}

pub(super) fn expand(
    ctx: &MaterializeContext<'_>,
    inputs: Vec<PathBuf>,
    configs: &mut Configs,
) -> BTreeSet<PathBuf> {
    let mut inputs = inputs;
    let mut seen = BTreeSet::new();
    let mut files = BTreeSet::new();
    while let Some(path) = inputs.pop() {
        if !seen.insert(path.clone()) {
            continue;
        }
        files.insert(path.clone());
        let Some(config) = configs.options(ctx, &path) else {
            continue;
        };
        let mut pending = vec![config];
        while let Some(value) = pending.pop() {
            if let Some(env) = value["env"].as_object() {
                pending.extend(env.values());
            }
            if let Some(overrides) = value["overrides"].as_array() {
                pending.extend(overrides);
            }
            if let Some(base) = value["extends"]
                .as_str()
                .and_then(|name| local(ctx, &path, name))
            {
                inputs.push(base);
            }
            for key in ["plugins", "presets"] {
                for item in value[key].as_array().into_iter().flatten() {
                    let Some(name) = item.as_str().or_else(|| item[0].as_str()) else {
                        continue;
                    };
                    files.extend(local(ctx, &path, name));
                }
            }
        }
    }
    files
}

pub(super) fn local(ctx: &MaterializeContext<'_>, from: &Path, name: &str) -> Option<PathBuf> {
    let name = name.strip_prefix("module:").unwrap_or(name);
    if !name.starts_with("./") && !name.starts_with("../") && !Path::new(name).is_absolute() {
        return None;
    }
    // Keep the literal candidate when the file was removed from the checkout.
    let base = from.parent()?;
    let path = ctx
        .resolver
        .resolve(name, from)
        .unwrap_or_else(|| crate::codebase::ts_resolver::normalize_path(&base.join(name)));
    path.starts_with(ctx.root).then_some(path)
}
