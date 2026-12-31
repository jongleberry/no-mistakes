use super::super::deadlines;
use super::ast_extract::literal_setup;
use super::{JestProjectEntry, JestRawOptions};
use crate::integration_tests::types::VitestSetupField;
use anyhow::{Context, Result};
use no_mistakes_testing_engine::vitest_project_merge::ModuleExtensions;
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
        let Some(jest_value) = object.get("jest").filter(|value| !value.is_null()) else {
            return Ok(JestRawOptions::default());
        };
        let jest_object = jest_value.as_object().ok_or_else(|| {
            anyhow::anyhow!("`jest` field in {} must be a JSON object", path.display())
        })?;
        return parse_json_object(jest_object, path);
    }
    parse_json_object(object, path)
}

/// A project folder's `package.json` needs no `jest` key: Jest uses its defaults without one.
pub(super) fn package_json_is_project(source: &str) -> bool {
    serde_json::from_str::<Map<String, Value>>(source).is_ok_and(|object| {
        object
            .get("jest")
            .is_none_or(|jest| jest.is_object() || jest.is_null())
    })
}

fn parse_json_object(object: &Map<String, Value>, path: &Path) -> Result<JestRawOptions> {
    let mut options = JestRawOptions::default();
    options.transforms.read_json(object);
    if let Some(value) = object.get("moduleFileExtensions") {
        options.module_extensions =
            ModuleExtensions::Known(json_string_array(value, "moduleFileExtensions")?);
    }
    parse_json_matchers(object, &mut options, path);
    parse_json_setups(object, path, &mut options)?;
    if let Some(mapper) = object.get("moduleNameMapper") {
        let parsed = recover(parse_json_mapper(mapper), path);
        options.mapper_unread = parsed.is_none();
        options.explicit_module_name_mapper = true;
        options.module_name_mapper = parsed.unwrap_or_default();
    }
    if let Some(timeout) = object.get("testTimeout") {
        options.deadlines.case = Some(deadlines::json_declaration(timeout, path));
    }
    if let Some(projects) = object.get("projects") {
        options.projects = recover(parse_json_projects(projects, path), path);
    }
    Ok(options)
}

fn parse_json_matchers(object: &Map<String, Value>, options: &mut JestRawOptions, path: &Path) {
    if let Some(display_name) = object.get("displayName") {
        options.display_name = parse_display_name(display_name);
    }
    if let Some(root_dir) = object.get("rootDir") {
        options.root_dir = recover(
            serde_json::from_value(root_dir.clone()).map_err(Into::into),
            path,
        );
        options.set_unread("rootDir", options.root_dir.is_none().then_some((path, 1)));
    }
    if let Some(roots) = object.get("roots") {
        options.roots = recover(json_string_array(roots, "roots"), path);
    }
    if let Some(test_match) = object.get("testMatch") {
        options.test_match = recover(json_string_array(test_match, "testMatch"), path);
        options.test_match_has_dynamic = options.test_match.is_none();
        options.set_unread(
            "testMatch",
            options.test_match.is_none().then_some((path, 1)),
        );
    }
    if let Some(test_regex) = object.get("testRegex") {
        options.test_regex = recover(json_string_or_array(test_regex, "testRegex"), path);
        options.set_unread(
            "testRegex",
            options.test_regex.is_none().then_some((path, 1)),
        );
    }
    if let Some(ignore) = object.get("testPathIgnorePatterns") {
        options.test_path_ignore_patterns =
            recover(json_string_array(ignore, "testPathIgnorePatterns"), path);
    }
}
fn recover<T>(value: Result<T>, path: &Path) -> Option<T> {
    value
        .inspect_err(|_| {
            crate::integration_tests::runner_config::record_unresolved_jest_config(path, 1);
        })
        .ok()
}

fn parse_json_setups(
    object: &Map<String, Value>,
    path: &Path,
    options: &mut JestRawOptions,
) -> Result<()> {
    for field in [
        VitestSetupField::SetupFiles,
        VitestSetupField::SetupFilesAfterEnv,
    ] {
        if let Some(setups) = object.get(field.as_str()) {
            options.explicit_setup_fields.insert(field);
            for specifier in json_string_array(setups, field.as_str())? {
                options
                    .setup_files
                    .push(literal_setup(field, specifier, path, 1));
            }
        }
    }
    for field in [
        VitestSetupField::GlobalSetup,
        VitestSetupField::GlobalTeardown,
    ] {
        if let Some(value) = object.get(field.as_str()) {
            options.explicit_setup_fields.insert(field);
            if let Some(specifier) = value.as_str() {
                options
                    .global_setup
                    .push(literal_setup(field, specifier.to_string(), path, 1));
            }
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
            parsed_projects.push(JestProjectEntry::Dynamic { line: 1 });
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
