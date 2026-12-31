use super::super::modules;
use super::Options;
use crate::integration_tests::test_config::vitest::Extends;
use crate::integration_tests::types::{VitestSetupDependency, VitestSetupField};
use anyhow::{Context, Result};
use serde_json::{Map, Value};
use std::path::Path;

pub(super) fn parse(object: &Map<String, Value>, path: &Path) -> Result<Options> {
    let extends =
        optional_bool(object, "extends")?
            .map(|value| if value { Extends::True } else { Extends::False });
    let mut suites = super::super::suites::Suites::default();
    if let Some(value) = object.get("includeSource") {
        let entries = value
            .as_array()
            .map_or(std::slice::from_ref(value), Vec::as_slice);
        let patterns: Vec<_> = entries
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_owned)
            .collect();
        let incomplete = patterns.len() != entries.len();
        let source = super::super::ListSource {
            patterns,
            module: path.to_owned(),
            names: Default::default(),
            bare: false,
        };
        suites.set_source(source, 1, incomplete);
    }
    for key in ["typecheck", "benchmark"] {
        if let Some(fields) = object.get(key).and_then(Value::as_object) {
            let suite = suites.get_mut(key);
            suite.enabled = fields
                .get("enabled")
                .map(|value| value.as_bool().ok_or_else(|| path.to_owned()));
            let include = optional_strings(fields, "include");
            let exclude = optional_strings(fields, "exclude");
            if include.is_err() || exclude.is_err() {
                suite.unresolved = Some(path.to_owned());
            }
            suite.include = include.unwrap_or_else(|_| Some(Vec::new()));
            suite.exclude = exclude.unwrap_or_default();
        }
    }
    let mut modules = modules::Modules::default();
    for field in modules::FIELDS {
        if let Some(value) = object.get(field.as_str()) {
            let name = value.as_str().map(str::to_owned);
            modules.insert(field, vec![modules::declaration(field, path, 1, name)]);
        }
    }
    Ok(Options {
        modules,
        suites,
        concurrent: object.get("sequence").and_then(sequence),
        deadlines: crate::integration_tests::types::DeclaredDeadlines {
            case: object
                .get("testTimeout")
                .map(|value| super::super::super::deadlines::json_declaration(value, path)),
            hook: object
                .get("hookTimeout")
                .map(|value| super::super::super::deadlines::json_declaration(value, path)),
            fixture: None,
        },
        name: optional_name(object)?,
        root: optional_string(object, "root")?.map(std::path::PathBuf::from),
        discovery_dir: optional_string(object, "dir")?.map(|dir| Ok(Some(dir.into()))),
        include: optional_strings(object, "include")?,
        exclude: optional_strings(object, "exclude")?,
        setup_files: dependencies(object, "setupFiles", VitestSetupField::SetupFiles, path)?,
        global_setup: dependencies(object, "globalSetup", VitestSetupField::GlobalSetup, path)?,
        setup_files_cleared: object
            .get("setupFiles")
            .is_some_and(|value| value == &Value::Array(vec![])),
        global_setup_cleared: object
            .get("globalSetup")
            .is_some_and(|value| value == &Value::Array(vec![])),
        deadline_extends: extends.clone(),
        extends,
        ..Options::default()
    })
}

pub(super) fn merge(base: &mut Options, nested: Options) {
    base.modules = nested.modules;
    base.suites = nested.suites;
    base.discovery_dir = nested.discovery_dir;
    base.concurrent = nested.concurrent.or(base.concurrent);
    base.deadlines = nested.deadlines;
    base.name = nested.name.or(base.name.take());
    base.root = nested.root.or(base.root.take());
    base.include = nested.include.or(base.include.take());
    base.exclude = nested.exclude.or(base.exclude.take());
    base.setup_files = nested.setup_files.or(base.setup_files.take());
    base.global_setup = nested.global_setup.or(base.global_setup.take());
    base.setup_files_cleared = nested.setup_files_cleared;
    base.global_setup_cleared = nested.global_setup_cleared;
    base.extends = nested.extends.or(base.extends.take());
}

fn optional_name(object: &Map<String, Value>) -> Result<Option<String>> {
    object
        .get("name")
        .map(|value| {
            value
                .as_str()
                .map(str::to_string)
                .or_else(|| {
                    value
                        .as_object()
                        .and_then(|name| name.get("label"))
                        .and_then(Value::as_str)
                        .map(str::to_string)
                })
                .with_context(|| {
                    "expected `name` to be a string or an object with a string `label`"
                })
        })
        .transpose()
}

fn optional_string(object: &Map<String, Value>, key: &str) -> Result<Option<String>> {
    object
        .get(key)
        .map(|value| {
            value
                .as_str()
                .map(str::to_string)
                .with_context(|| format!("expected `{key}` to be a string"))
        })
        .transpose()
}

fn optional_bool(object: &Map<String, Value>, key: &str) -> Result<Option<bool>> {
    object
        .get(key)
        .map(|value| {
            value
                .as_bool()
                .with_context(|| format!("expected `{key}` to be a boolean"))
        })
        .transpose()
}

fn optional_strings(object: &Map<String, Value>, key: &str) -> Result<Option<Vec<String>>> {
    object.get(key).map(|value| strings(value, key)).transpose()
}

fn strings(value: &Value, key: &str) -> Result<Vec<String>> {
    if let Some(value) = value.as_str() {
        return Ok(vec![value.to_string()]);
    }
    value
        .as_array()
        .with_context(|| format!("expected `{key}` to be a string or string array"))?
        .iter()
        .map(|value| {
            value
                .as_str()
                .map(str::to_string)
                .with_context(|| format!("expected `{key}` entries to be strings"))
        })
        .collect()
}

fn dependencies(
    object: &Map<String, Value>,
    key: &str,
    field: VitestSetupField,
    path: &Path,
) -> Result<Option<Vec<VitestSetupDependency>>> {
    let Some(value) = object.get(key) else {
        return Ok(None);
    };
    let values = strings(value, key)?;
    Ok(Some(
        values
            .into_iter()
            .map(|specifier| modules::declaration(field, path, 1, Some(specifier)))
            .collect(),
    ))
}

fn sequence(value: &Value) -> Option<bool> {
    match value.as_object() {
        Some(object) => object
            .get("concurrent")
            .map(|value| value.as_bool().unwrap_or(true)),
        None => Some(true),
    }
}
