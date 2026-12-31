//! Expand only a ts-jest helper whose input comes from a known JSON import.
//! The config can import a different tsconfig from the one that owns a test.
use super::super::Scope;
use super::{
    entries::{upsert_entry, Entry},
    shared, BTreeMap, Expression, JestRawOptions,
};
use crate::integration_tests::runner_config::{cached_sources, read_request_source};
use crate::integration_tests::test_config::jest::mapper::slash_path;
use serde_json::Value;
use std::path::Path;
use std::sync::Arc;

pub(super) fn expand(
    value: &Expression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    scope: &Scope<'_>,
    options: &mut JestRawOptions,
) -> Option<()> {
    let Expression::CallExpression(call) = shared::expression_value(value, bindings) else {
        return None;
    };
    let Expression::Identifier(id) = &call.callee else {
        return None;
    };
    let helper = scope.imports.get(id.name.as_str())?;
    if helper.source != "ts-jest" || helper.imported != "pathsToModuleNameMapper" {
        return None;
    }
    let mut args = call.arguments.iter();
    let input = args.next()?.as_expression()?;
    let prefix = match args.next() {
        Some(arg) => {
            let Expression::ObjectExpression(opts) =
                shared::expression_value(arg.as_expression()?, bindings)
            else {
                return None;
            };
            parse_options(opts, bindings, source)?
        }
        None => String::new(),
    };
    if args.next().is_some() {
        return None;
    }
    let (config, field) = config_import(input, scope)?;
    let path = scope.resolver().resolve(config, scope.path)?;
    let json = read_config(&path)?;
    let paths = json.pointer(field)?.as_object()?;
    let entries = paths
        .iter()
        .map(|(key, targets)| entry(key, targets, &prefix))
        .collect::<Option<Vec<_>>>()?;
    options.imported_configs.insert(path);
    for item in entries {
        upsert_entry(
            &mut options.module_name_mapper,
            &mut options.require_resolve_mappers,
            item,
            None,
        );
    }
    Some(())
}

fn parse_options(
    opts: &oxc_ast::ast::ObjectExpression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
) -> Option<String> {
    let mut prefix = String::new();
    for prop in &opts.properties {
        let oxc_ast::ast::ObjectPropertyKind::ObjectProperty(prop) = prop else {
            return None;
        };
        if prop.key.is_computed() {
            return None;
        }
        let value = shared::expression_value(&prop.value, bindings);
        match shared::property_key_name(&prop.key)?.as_str() {
            "prefix" => prefix = shared::optional_string(value, source)?,
            "useESM" => match value {
                Expression::BooleanLiteral(flag) if !flag.value => {}
                _ => return None,
            },
            _ => return None,
        }
    }
    Some(prefix)
}

fn config_import<'a>(
    input: &Expression<'_>,
    scope: &'a Scope<'_>,
) -> Option<(&'a str, &'static str)> {
    let Expression::StaticMemberExpression(paths) = input else {
        return None;
    };
    if paths.property.name != "paths" {
        return None;
    }
    let (local, named) = match &paths.object {
        Expression::Identifier(id) => (id, true),
        Expression::StaticMemberExpression(member) if member.property.name == "compilerOptions" => {
            let Expression::Identifier(id) = &member.object else {
                return None;
            };
            (id, false)
        }
        _ => return None,
    };
    let import = scope.imports.get(local.name.as_str())?;
    if (named && import.imported == "compilerOptions")
        || (!named && matches!(import.imported.as_str(), "default" | "*"))
    {
        Some((&import.source, "/compilerOptions/paths"))
    } else {
        None
    }
}

fn read_config(path: &Path) -> Option<Arc<Value>> {
    if let Some(sources) = cached_sources() {
        return sources.task_config(path, &slash_path(path)).ok();
    }
    let source = read_request_source(path).ok()?;
    jsonc_parser::parse_to_serde_value::<Option<Value>>(&source, &Default::default())
        .ok()?
        .map(Arc::new)
}

fn entry(key: &str, targets: &Value, prefix: &str) -> Option<Entry> {
    let mut parts = key.split('*');
    let start = regex::escape(parts.next()?);
    let end = parts.next();
    if parts.next().is_some() {
        return None;
    }
    let pattern = match end {
        Some(end) => format!("^{start}(.*){}$", regex::escape(end)),
        None => format!("^{start}$"),
    };
    let separator = if prefix.is_empty() || prefix.ends_with('/') {
        ""
    } else {
        "/"
    };
    let targets = targets
        .as_array()?
        .iter()
        .map(|target| {
            let target = target.as_str()?;
            let target = if prefix.is_empty() {
                target
            } else {
                target.strip_prefix("./").unwrap_or(target)
            };
            let target = target.replace('*', "$1");
            Some(format!("{prefix}{separator}{target}"))
        })
        .collect::<Option<Vec<_>>>()?;
    Some((pattern, targets))
}
