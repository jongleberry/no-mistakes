use super::super::deadlines;
use super::ast_extract::literal_setup;
use super::{JestProjectEntry, JestRawOptions};
use crate::integration_tests::types::VitestSetupField;
use anyhow::{Context, Result};
use serde_json::{Map, Value};
use std::path::Path;

pub(super) fn parse_json_options(path: &Path, source: &str) -> Result<JestRawOptions> {
    let value: Value = serde_json::from_str(source)
        .with_context(|| format!("invalid Jest JSON config: {}", path.display()))?;
    let object = value
        .as_object()
        .ok_or_else(|| anyhow::anyhow!("Jest JSON config must be an object: {}", path.display()))?;
    let is_package_json = path
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name == "package.json");
    if is_package_json {
        let Some(jest_value) = object.get("jest") else {
            return Ok(JestRawOptions::default());
        };
        let jest_object = jest_value.as_object().ok_or_else(|| {
            anyhow::anyhow!("`jest` field in {} must be a JSON object", path.display())
        })?;
        return parse_json_object(jest_object, path);
    }
    parse_json_object(object, path)
}

pub(super) fn package_json_has_jest_config(source: &str) -> bool {
    serde_json::from_str::<Value>(source)
        .ok()
        .and_then(|value| value.get("jest").and_then(Value::as_object).cloned())
        .is_some()
}

fn parse_json_object(object: &Map<String, Value>, path: &Path) -> Result<JestRawOptions> {
    let mut options = JestRawOptions::default();
    parse_json_matchers(object, &mut options)?;
    parse_json_setups(object, path, &mut options)?;
    if let Some(mapper) = object.get("moduleNameMapper") {
        options.module_name_mapper = parse_json_mapper(mapper)?;
    }
    if let Some(timeout) = object.get("testTimeout") {
        options.deadlines.case = Some(deadlines::json_declaration(timeout, path));
    }
    if let Some(projects) = object.get("projects") {
        options.projects = Some(parse_json_projects(projects, path)?);
    }
    Ok(options)
}

fn parse_json_matchers(object: &Map<String, Value>, options: &mut JestRawOptions) -> Result<()> {
    if let Some(display_name) = object.get("displayName") {
        options.display_name = parse_display_name(display_name);
    }
    if let Some(root_dir) = object.get("rootDir").and_then(Value::as_str) {
        options.root_dir = Some(root_dir.to_string());
    }
    if let Some(roots) = object.get("roots") {
        options.roots = Some(json_string_array(roots, "roots")?);
    }
    if let Some(test_match) = object.get("testMatch") {
        options.test_match = Some(json_string_array(test_match, "testMatch")?);
    }
    if let Some(test_regex) = object.get("testRegex") {
        options.test_regex = Some(json_string_or_array(test_regex, "testRegex")?);
    }
    if let Some(ignore) = object.get("testPathIgnorePatterns") {
        options.test_path_ignore_patterns =
            Some(json_string_array(ignore, "testPathIgnorePatterns")?);
    }
    Ok(())
}

fn parse_json_setups(
    object: &Map<String, Value>,
    path: &Path,
    options: &mut JestRawOptions,
) -> Result<()> {
    for field_name in ["setupFiles", "setupFilesAfterEnv"] {
        if let Some(setups) = object.get(field_name) {
            for specifier in json_string_array(setups, field_name)? {
                options.setup_files.push(literal_setup(
                    VitestSetupField::SetupFiles,
                    specifier,
                    path,
                    1,
                ));
            }
        }
    }
    for field_name in ["globalSetup", "globalTeardown"] {
        if let Some(specifier) = object.get(field_name).and_then(Value::as_str) {
            options.global_setup.push(literal_setup(
                VitestSetupField::GlobalSetup,
                specifier.to_string(),
                path,
                1,
            ));
        }
    }
    Ok(())
}

fn parse_json_mapper(mapper: &Value) -> Result<Vec<(String, Vec<String>)>> {
    let map_obj = mapper
        .as_object()
        .ok_or_else(|| anyhow::anyhow!("expected object for Jest `moduleNameMapper`"))?;
    let mut entries = Vec::with_capacity(map_obj.len());
    for (pattern, target) in map_obj {
        entries.push((
            pattern.clone(),
            json_string_or_array(target, "moduleNameMapper")?,
        ));
    }
    Ok(entries)
}

fn parse_json_projects(projects: &Value, path: &Path) -> Result<Vec<JestProjectEntry>> {
    let items = projects
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("expected array for Jest `projects`"))?;
    let mut parsed_projects = Vec::with_capacity(items.len());
    for item in items {
        if let Some(path_str) = item.as_str() {
            parsed_projects.push(JestProjectEntry::Path(path_str.to_string()));
        } else if let Some(child_obj) = item.as_object() {
            parsed_projects.push(JestProjectEntry::Inline(Box::new(parse_json_object(
                child_obj, path,
            )?)));
        } else {
            anyhow::bail!("unsupported entry in Jest JSON `projects`");
        }
    }
    Ok(parsed_projects)
}

fn parse_display_name(value: &Value) -> Option<String> {
    value.as_str().map(str::to_string).or_else(|| {
        value
            .as_object()
            .and_then(|obj| obj.get("name"))
            .and_then(Value::as_str)
            .map(str::to_string)
    })
}

fn json_string_array(value: &Value, field: &str) -> Result<Vec<String>> {
    let items = value
        .as_array()
        .ok_or_else(|| anyhow::anyhow!("expected string array for Jest `{field}`"))?;
    items
        .iter()
        .map(|item| {
            item.as_str()
                .map(str::to_string)
                .ok_or_else(|| anyhow::anyhow!("expected string in Jest `{field}`"))
        })
        .collect()
}

fn json_string_or_array(value: &Value, field: &str) -> Result<Vec<String>> {
    if let Some(text) = value.as_str() {
        return Ok(vec![text.to_string()]);
    }
    json_string_array(value, field)
}
