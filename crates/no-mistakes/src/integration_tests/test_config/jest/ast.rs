use super::super::{deadlines, shared};
use super::ast_extract::{
    extract_module_name_mapper, extract_setup_list, extract_single_setup, extract_string_array,
    extract_test_regex,
};
use super::{JestProjectEntry, JestRawOptions};
use crate::codebase::ts_source::{line_number, unwrap_ts_wrappers};
use crate::integration_tests::types::VitestSetupField;
use anyhow::Result;
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind, Program};
use oxc_span::GetSpan;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) fn parse_program_options(
    program: &Program<'_>,
    source: &str,
    path: &Path,
) -> Result<JestRawOptions> {
    let bindings = shared::top_level_object_bindings(program);
    let Some(root_object) = shared::default_export_object(program, &bindings) else {
        return Ok(JestRawOptions::default());
    };
    parse_object_options(root_object, &bindings, source, path)
}

fn parse_object_options(
    object: &ObjectExpression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    path: &Path,
) -> Result<JestRawOptions> {
    let mut options = JestRawOptions::default();
    let mut seen_spreads = BTreeSet::new();
    apply_object_properties(
        object,
        bindings,
        source,
        path,
        &mut seen_spreads,
        &mut options,
    )?;
    Ok(options)
}

fn apply_object_properties(
    object: &ObjectExpression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    path: &Path,
    seen_spreads: &mut BTreeSet<String>,
    options: &mut JestRawOptions,
) -> Result<()> {
    for property in &object.properties {
        match property {
            ObjectPropertyKind::SpreadProperty(spread) => {
                if let Some(target) =
                    shared::expression_config_object(&spread.argument, bindings, seen_spreads)
                {
                    apply_object_properties(target, bindings, source, path, seen_spreads, options)?;
                }
            }
            ObjectPropertyKind::ObjectProperty(prop) => {
                let Some(key) = shared::property_key_name(&prop.key) else {
                    continue;
                };
                let value = shared::expression_value(&prop.value, bindings);
                apply_property(&key, value, bindings, source, path, options)?;
            }
            ObjectPropertyKind::MethodProperty(_) => {}
        }
    }
    Ok(())
}

fn apply_property(
    key: &str,
    value: &Expression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    path: &Path,
    options: &mut JestRawOptions,
) -> Result<()> {
    let value = unwrap_ts_wrappers(value);
    match key {
        "displayName" => options.display_name = extract_display_name(value, bindings, source),
        "rootDir" => options.root_dir = shared::optional_string(value, source),
        "roots" => options.roots = Some(extract_string_array(value, bindings, source, "roots")?),
        "testMatch" => {
            options.test_match = Some(extract_string_array(value, bindings, source, "testMatch")?);
        }
        "testRegex" => options.test_regex = Some(extract_test_regex(value, bindings, source)?),
        "testPathIgnorePatterns" => {
            options.test_path_ignore_patterns = Some(extract_string_array(
                value,
                bindings,
                source,
                "testPathIgnorePatterns",
            )?);
        }
        "setupFiles" | "setupFilesAfterEnv" => {
            options.setup_files.extend(extract_setup_list(
                value,
                bindings,
                source,
                path,
                VitestSetupField::SetupFiles,
            ));
        }
        "globalSetup" | "globalTeardown" => {
            if let Some(dep) =
                extract_single_setup(value, source, path, VitestSetupField::GlobalSetup)
            {
                options.global_setup.push(dep);
            }
        }
        "moduleNameMapper" => {
            options.module_name_mapper = extract_module_name_mapper(value, bindings, source)?;
        }
        "testTimeout" => {
            options.deadlines.case = Some(deadlines::declaration(value, path));
        }
        "projects" => {
            options.projects = Some(extract_projects(value, bindings, source, path)?);
        }
        _ => {}
    }
    Ok(())
}

fn extract_projects(
    value: &Expression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    path: &Path,
) -> Result<Vec<JestProjectEntry>> {
    let line = line_number(source, value.span().start) as u32;
    let Expression::ArrayExpression(array) = value else {
        return Ok(vec![JestProjectEntry::Dynamic { line }]);
    };
    let mut entries = Vec::new();
    for element in &array.elements {
        let Some(expr) = element.as_expression() else {
            entries.push(JestProjectEntry::Dynamic { line });
            continue;
        };
        let resolved = unwrap_ts_wrappers(shared::expression_value(expr, bindings));
        if let Some(path_str) = shared::optional_string(resolved, source) {
            entries.push(JestProjectEntry::Path(path_str));
            continue;
        }
        let mut seen = BTreeSet::new();
        if let Some(object) = shared::expression_config_object(resolved, bindings, &mut seen) {
            let child = parse_object_options(object, bindings, source, path)?;
            entries.push(JestProjectEntry::Inline(Box::new(child)));
        } else {
            let item_line = line_number(source, expr.span().start) as u32;
            entries.push(JestProjectEntry::Dynamic { line: item_line });
        }
    }
    Ok(entries)
}

fn extract_display_name(
    value: &Expression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
) -> Option<String> {
    if let Some(name) = shared::optional_string(value, source) {
        return Some(name);
    }
    let mut seen = BTreeSet::new();
    let object = shared::expression_config_object(value, bindings, &mut seen)?;
    object.properties.iter().find_map(|property| {
        let ObjectPropertyKind::ObjectProperty(prop) = property else {
            return None;
        };
        (shared::property_key_name(&prop.key).as_deref() == Some("name")).then(|| {
            let name_expr = shared::expression_value(&prop.value, bindings);
            shared::optional_string(unwrap_ts_wrappers(name_expr), source)
        })?
    })
}
