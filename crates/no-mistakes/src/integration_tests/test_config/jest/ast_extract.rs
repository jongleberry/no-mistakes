use super::super::shared;
use crate::codebase::ts_source::{line_number, unwrap_ts_wrappers};
use crate::integration_tests::types::{VitestSetupDependency, VitestSetupField};
use anyhow::Result;
use oxc_ast::ast::{ArrayExpressionElement, Expression, ObjectPropertyKind};
use oxc_span::GetSpan;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) fn extract_string_array(
    value: &Expression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    field: &str,
) -> Result<Vec<String>> {
    let Expression::ArrayExpression(array) = value else {
        anyhow::bail!("expected array of strings for Jest `{field}`");
    };
    let mut values = Vec::new();
    for element in &array.elements {
        let expr = element
            .as_expression()
            .ok_or_else(|| anyhow::anyhow!("unsupported spread or hole in Jest `{field}`"))?;
        let resolved = unwrap_ts_wrappers(shared::expression_value(expr, bindings));
        let text = shared::optional_string(resolved, source)
            .ok_or_else(|| anyhow::anyhow!("expected string literal in Jest `{field}`"))?;
        values.push(text);
    }
    Ok(values)
}

pub(super) fn extract_regex_pattern(value: &Expression<'_>, source: &str) -> Option<String> {
    shared::optional_string(value, source).or_else(|| match value {
        Expression::RegExpLiteral(regex) => Some(regex.regex.pattern.text.to_string()),
        _ => None,
    })
}

pub(super) fn extract_setup_list(
    value: &Expression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    path: &Path,
    field: VitestSetupField,
) -> Vec<VitestSetupDependency> {
    let line = line_number(source, value.span().start) as u32;
    let Expression::ArrayExpression(array) = value else {
        return vec![dynamic_setup(field, source, value, path, line)];
    };
    let mut deps = Vec::new();
    for element in &array.elements {
        if let ArrayExpressionElement::SpreadElement(spread) = element {
            let constant = unwrap_ts_wrappers(shared::expression_value(&spread.argument, bindings));
            // One level is enough, and a constant that spreads itself has no end.
            if let Expression::ArrayExpression(items) = constant {
                if !items.elements.iter().any(|item| item.is_spread()) {
                    let items = extract_setup_list(constant, bindings, source, path, field);
                    deps.extend(items);
                    continue;
                }
            }
            let spread_line = line_number(source, spread.span().start) as u32;
            deps.push(dynamic_setup(
                field,
                source,
                &spread.argument,
                path,
                spread_line,
            ));
            continue;
        }
        let Some(expr) = element.as_expression() else {
            continue;
        };
        let resolved = unwrap_ts_wrappers(shared::expression_value(expr, bindings));
        let item_line = line_number(source, expr.span().start) as u32;
        if let Some(specifier) = shared::optional_string(resolved, source) {
            deps.push(literal_setup(field, specifier, path, item_line));
        } else if let Some(file) = super::ast::root_dir::evaluate_file(resolved, bindings) {
            let mut dep = literal_setup(field, file, path, item_line);
            dep.resolution_base = path.parent().unwrap_or(path).to_path_buf();
            deps.push(dep);
        } else {
            deps.push(dynamic_setup(field, source, expr, path, item_line));
        }
    }
    deps
}

pub(super) fn extract_single_setup(
    value: &Expression<'_>,
    source: &str,
    path: &Path,
    field: VitestSetupField,
) -> Option<VitestSetupDependency> {
    if matches!(value, Expression::NullLiteral(_)) {
        return None;
    }
    let line = line_number(source, value.span().start) as u32;
    if let Some(specifier) = shared::optional_string(value, source) {
        Some(literal_setup(field, specifier, path, line))
    } else {
        Some(dynamic_setup(field, source, value, path, line))
    }
}

pub(super) fn extract_module_name_mapper(
    value: &Expression<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
    path: &Path,
    options: &mut super::JestRawOptions,
) {
    let object = shared::expression_config_object(value, bindings, &mut BTreeSet::new());
    options.mapper_unread = object.is_none();
    options.unread_mapper_patterns = object.map(|_| Vec::new());
    options.module_name_mapper.clear();
    for property in object.into_iter().flat_map(|object| &object.properties) {
        if let Some(entry) = mapper_entry(property, bindings, source) {
            options.module_name_mapper.push(entry);
        } else {
            options.mapper_unread = true;
            options.record_mapper_pattern(property);
        }
    }
    if options.mapper_unread {
        crate::integration_tests::runner_config::record_jest_gap(
            path,
            crate::integration_tests::types::JestGap::Setting("moduleNameMapper".into()),
        );
    }
}

pub(super) fn mapper_entry(
    property: &ObjectPropertyKind<'_>,
    bindings: &BTreeMap<String, &Expression<'_>>,
    source: &str,
) -> Option<(String, Vec<String>)> {
    let ObjectPropertyKind::ObjectProperty(prop) = property else {
        return None;
    };
    let pattern = shared::property_key_name(&prop.key)?;
    let target = unwrap_ts_wrappers(shared::expression_value(&prop.value, bindings));
    let replacements = if let Some(single) = shared::optional_string(target, source) {
        vec![single]
    } else {
        extract_string_array(target, bindings, source, "moduleNameMapper").ok()?
    };
    Some((pattern, replacements))
}

pub(super) fn literal_setup(
    field: VitestSetupField,
    specifier: String,
    path: &Path,
    line: u32,
) -> VitestSetupDependency {
    setup_dep(field, Some(specifier), None, path, line)
}

pub(super) fn dynamic_setup(
    field: VitestSetupField,
    source: &str,
    expr: &Expression<'_>,
    path: &Path,
    line: u32,
) -> VitestSetupDependency {
    let span = expr.span();
    let snippet = source
        .get(span.start as usize..span.end as usize)
        .unwrap_or("<dynamic>")
        .trim();
    setup_dep(field, None, Some(snippet.to_string()), path, line)
}

fn setup_dep(
    field: VitestSetupField,
    specifier: Option<String>,
    dynamic_expression: Option<String>,
    path: &Path,
    line: u32,
) -> VitestSetupDependency {
    VitestSetupDependency {
        field,
        specifier,
        dynamic_expression,
        needs_final_catalog_reparse: false,
        unresolved_config_extends: None,
        config_extends_provenance: false,
        resolved_path: None,
        resolution_base: std::path::PathBuf::new(),
        declaration_path: path.to_path_buf(),
        declaration_line: line,
        trigger_paths: BTreeSet::from([path.to_path_buf()]),
        resolver_candidate_paths: BTreeSet::new(),
        conservative_specifiers: BTreeSet::new(),
        transitive_trigger_paths: BTreeSet::new(),
    }
}
