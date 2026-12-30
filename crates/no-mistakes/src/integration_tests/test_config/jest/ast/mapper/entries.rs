use super::super::{root_dir, Scope};
use super::{shared, ts_jest, BTreeMap, Expression, JestRawOptions, ObjectPropertyKind};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::jest::mapper::slash_path;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(super) type Entry = (String, Vec<String>);
type Bindings<'a> = BTreeMap<String, &'a Expression<'a>>;

pub(super) fn upsert_entry(
    entries: &mut Vec<Entry>,
    require_froms: &mut BTreeMap<String, PathBuf>,
    entry: Entry,
    require_from: Option<PathBuf>,
) {
    match require_from {
        Some(from) => {
            require_froms.insert(entry.0.clone(), from);
        }
        None => {
            require_froms.remove(&entry.0);
        }
    }
    if let Some((_, existing)) = entries.iter_mut().find(|(key, _)| key == &entry.0) {
        *existing = entry.1;
    } else {
        entries.push(entry);
    }
}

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
    options.require_resolve_mappers.clear();
    if let Some(object) = object {
        for property in &object.properties {
            if let Some((entry, require_from)) = mapper_entry(property, bindings, source, scope) {
                upsert_entry(
                    &mut options.module_name_mapper,
                    &mut options.require_resolve_mappers,
                    entry,
                    require_from,
                );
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
) -> Option<(Entry, Option<PathBuf>)> {
    let ObjectPropertyKind::ObjectProperty(prop) = property else {
        return None;
    };
    let pattern = shared::property_key_name(&prop.key)?;
    let target = unwrap_ts_wrappers(shared::expression_value(&prop.value, bindings));
    let mut bare_require = false;
    let replacements = if let Expression::ArrayExpression(array) = target {
        array
            .elements
            .iter()
            .map(|item| {
                let (value, is_require) =
                    replacement(item.as_expression()?, bindings, source, scope)?;
                bare_require |= is_require;
                Some(value)
            })
            .collect::<Option<Vec<_>>>()?
    } else {
        let (value, is_require) = replacement(target, bindings, source, scope)?;
        bare_require = is_require;
        vec![value]
    };
    let require_from = bare_require.then(|| scope.path.to_path_buf());
    Some(((pattern, replacements), require_from))
}

fn replacement(
    value: &Expression<'_>,
    bindings: &Bindings<'_>,
    source: &str,
    scope: &Scope<'_>,
) -> Option<(String, bool)> {
    let value = unwrap_ts_wrappers(shared::expression_value(value, bindings));
    if let Some(text) = shared::optional_string(value, source) {
        return Some((text, false));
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
            return Some((format!("{}{suffix}", slash_path(directory)), false));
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
            // Resolved later with require conditions from the config file origin.
            return Some((specifier, true));
        }
        return Some((slash_path(&directory.join(specifier)), false));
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
        return Some((
            slash_path(&directory.join(root_dir::literal_segments(args)?)),
            false,
        ));
    }
    Some((
        root_dir::evaluate(value, bindings, source, scope.path)?,
        false,
    ))
}
