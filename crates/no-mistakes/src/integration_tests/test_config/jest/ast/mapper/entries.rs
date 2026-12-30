use super::super::{root_dir, Scope};
use super::{shared, ts_jest, BTreeMap, Expression, JestRawOptions, ObjectPropertyKind};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::jest::mapper::slash_path;
use std::collections::BTreeSet;
use std::path::Path;

pub(super) type Entry = (String, Vec<String>);
type Bindings<'a> = BTreeMap<String, &'a Expression<'a>>;

pub(in super::super) fn extract(
    value: &Expression<'_>,
    bindings: &Bindings<'_>,
    source: &str,
    scope: &Scope<'_>,
    options: &mut JestRawOptions,
) {
    let object = shared::expression_config_object(value, bindings, &mut BTreeSet::new());
    options.mapper_unread = false;
    options.unread_mapper_patterns = object.map(|_| Vec::new());
    options.module_name_mapper.clear();
    if let Some(object) = object {
        for property in &object.properties {
            if let Some(entry) = mapper_entry(property, bindings, source, scope) {
                options.module_name_mapper.push(entry);
                continue;
            }
            if let ObjectPropertyKind::SpreadProperty(spread) = property {
                if ts_jest::expand(&spread.argument, bindings, source, scope, options).is_some() {
                    continue;
                }
            }
            options.mapper_unread = true;
            options.record_mapper_pattern(property);
        }
    } else {
        options.mapper_unread = ts_jest::expand(value, bindings, source, scope, options).is_none();
    }
    if options.mapper_unread {
        crate::integration_tests::runner_config::record_jest_gap(
            scope.path,
            crate::integration_tests::types::JestGap::Setting("moduleNameMapper".into()),
        );
    }
}

pub(super) fn mapper_entry(
    property: &ObjectPropertyKind<'_>,
    bindings: &Bindings<'_>,
    source: &str,
    scope: &Scope<'_>,
) -> Option<Entry> {
    let ObjectPropertyKind::ObjectProperty(prop) = property else {
        return None;
    };
    let pattern = shared::property_key_name(&prop.key)?;
    let target = unwrap_ts_wrappers(shared::expression_value(&prop.value, bindings));
    let replacements = if let Expression::ArrayExpression(array) = target {
        array
            .elements
            .iter()
            .map(|item| replacement(item.as_expression()?, bindings, source, scope))
            .collect::<Option<Vec<_>>>()?
    } else {
        vec![replacement(target, bindings, source, scope)?]
    };
    Some((pattern, replacements))
}

fn replacement(
    value: &Expression<'_>,
    bindings: &Bindings<'_>,
    source: &str,
    scope: &Scope<'_>,
) -> Option<String> {
    let value = unwrap_ts_wrappers(shared::expression_value(value, bindings));
    if let Some(text) = shared::optional_string(value, source) {
        return Some(text);
    }
    let directory = scope.path.parent()?;
    if let Expression::TemplateLiteral(template) = value {
        let [base] = template.expressions.as_slice() else {
            return None;
        };
        let [first, last] = template.quasis.as_slice() else {
            return None;
        };
        let suffix = last.value.cooked.as_ref()?.as_str()?;
        if base.is_specific_id("__dirname") && first.value.raw.is_empty() && suffix.starts_with('/')
        {
            return Some(format!("{}{suffix}", slash_path(directory)));
        }
        return None;
    }
    let Expression::CallExpression(call) = value else {
        return None;
    };
    let Expression::StaticMemberExpression(method) = &call.callee else {
        return None;
    };
    if method.object.is_specific_id("require") && method.property.name == "resolve" {
        let specifier = root_dir::evaluate_file(value, bindings)?;
        if !specifier.starts_with('.') && !Path::new(&specifier).is_absolute() {
            // The normal resolver distinguishes workspace packages from external packages.
            return Some(specifier);
        }
        return Some(slash_path(&directory.join(specifier)));
    }
    if !method.object.is_specific_id("path")
        || !matches!(method.property.name.as_str(), "join" | "resolve")
    {
        return None;
    }
    let mut args = call.arguments.iter();
    if scope.at_root
        && matches!(args.next()?.as_expression()?, Expression::CallExpression(cwd)
        if cwd.arguments.is_empty() && matches!(&cwd.callee, Expression::StaticMemberExpression(m)
            if m.object.is_specific_id("process") && m.property.name == "cwd"))
    {
        return Some(slash_path(
            &directory.join(root_dir::literal_segments(args)?),
        ));
    }
    root_dir::evaluate(value, bindings, source, scope.path)
}
