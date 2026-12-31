//! Config fields that a statement can change without changing which tests run.
use super::super::objects::expression_object;
use super::super::objects::spread_keys::{ROOT_KEYS, TEST_KEYS};
use super::{calls, Ctx};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::shared;
use oxc_ast::ast::{Expression, ObjectProperty, ObjectPropertyKind, StaticMemberExpression};

mod names;
use names::{
    ARRAY_CALLBACK_METHODS, CONFIG_FIELDS, LIST_FIELDS, READING_METHODS, ROOT_FIELDS, TEST_FIELDS,
};

const LISTS: &[&str] = &[
    "include",
    "exclude",
    "projects",
    "setupFiles",
    "globalSetup",
];

pub(super) fn reading_method(name: &str) -> bool {
    READING_METHODS.contains(&name)
}

pub(super) fn callback_receives_receiver(name: &str) -> bool {
    ARRAY_CALLBACK_METHODS.contains(&name)
}

/// `console.log(config)`, `JSON.stringify(config)` and `list.concat(other)` only read
/// their arguments.
pub(super) fn only_reads(callee: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    matches!(callee, Expression::StaticMemberExpression(member)
        if reading_method(member.property.name.as_str())
            || ["console", "JSON"].into_iter().any(|name| member.object.is_specific_id(name)
            && !ctx.bindings.contains_key(name)
            && !ctx.imports.contains_key(name)))
}

/// `module.exports = config` and `exports.name = value` define the module.
pub(super) fn is_export(member: &StaticMemberExpression<'_>) -> bool {
    member.object.is_specific_id("exports")
        || (member.object.is_specific_id("module") && member.property.name == "exports")
}

/// `module.exports.name = value` reads the value, but it can replace a field of a config
/// that `module.exports` already holds.
pub(super) fn is_named_export(member: &StaticMemberExpression<'_>) -> bool {
    matches!(unwrap_ts_wrappers(&member.object), Expression::StaticMemberExpression(exports)
        if exports.object.is_specific_id("module") && is_export(exports))
}

/// Unread entries of an `exclude` list only keep the selection broader.
pub(in super::super) fn is_exclude_list(property: &ObjectProperty<'_>) -> bool {
    shared::property_key_name(&property.key).as_deref() == Some("exclude")
        && matches!(
            unwrap_ts_wrappers(&property.value),
            Expression::ArrayExpression(_)
        )
}

/// `config.test.reporters` as `config` and `["test", "reporters"]`.
pub(super) fn member_path<'m>(
    member: &'m StaticMemberExpression<'_>,
) -> Option<(&'m str, Vec<&'m str>)> {
    let mut path = vec![member.property.name.as_str()];
    let mut object = unwrap_ts_wrappers(&member.object);
    while let Expression::StaticMemberExpression(member) = object {
        path.push(member.property.name.as_str());
        object = unwrap_ts_wrappers(&member.object);
    }
    path.reverse();
    match object {
        Expression::Identifier(config) => Some((config.name.as_str(), path)),
        _ => None,
    }
}

/// Whether this can be a field that selects tests, of an object that a config spreads.
pub(super) fn member_selects(member: &StaticMemberExpression<'_>) -> bool {
    member_path(member)
        .is_none_or(|(_, path)| ROOT_KEYS.contains(&path[0]) || TEST_KEYS.contains(&path[0]))
}

/// Whether this is a field of a local config that cannot change which tests run. Unknown
/// fields return `false`: `presets.unit` may be the `include` of a project.
pub(super) fn member_keeps_tests(member: &StaticMemberExpression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    let Some((config, path)) = member_path(member) else {
        return false;
    };
    if skips_lists(config, &path, ctx) {
        return true;
    }
    let literal = ctx
        .bindings
        .get(config)
        .is_some_and(|value| matches!(unwrap_ts_wrappers(value), Expression::ObjectExpression(_)));
    match path.as_slice() {
        ["test", field, ..] => TEST_FIELDS.contains(field),
        // `patterns.server` of `const patterns = { server: ['...'] }` is a list of tests.
        [field, ..] => {
            (ROOT_FIELDS.contains(field) && !literal)
                || ((ROOT_FIELDS.contains(field) || CONFIG_FIELDS.contains(field))
                    && holds_config(config, ctx))
        }
        [] => false,
    }
}

/// Whether the path goes through a known field of an object that also holds lists of
/// tests, as in `shared.coverage.reporter` or `groups.unit.env.CI`.
fn skips_lists(config: &str, path: &[&str], ctx: &Ctx<'_, '_>) -> bool {
    let mut value = ctx.bindings.get(config).copied();
    for field in path {
        let Some(object) = value.and_then(|value| expression_object(value, &ctx.bindings)) else {
            return false;
        };
        let property = |name| shared::property_expression_deep(object, name, &ctx.bindings);
        let next = property(field);
        // A group of projects can have such a name too: `{ projects: { ... }, server: { ... } }`.
        let is_test = LISTS.iter().any(|list| {
            property(list).is_some_and(|value| expression_object(value, &ctx.bindings).is_none())
        });
        if TEST_FIELDS.contains(field) && is_test {
            // `lists.server` next to `lists.include` can be a list of tests.
            return LIST_FIELDS.contains(field) || !next.is_some_and(is_list);
        }
        value = next;
    }
    false
}

/// Whether a local name holds a config: `defineConfig(...)`, an object with `test`, or
/// one with only other config fields, where just `plugins` is a list.
fn holds_config(name: &str, ctx: &Ctx<'_, '_>) -> bool {
    match ctx
        .bindings
        .get(name)
        .map(|value| unwrap_ts_wrappers(value))
    {
        Some(Expression::CallExpression(call)) => calls::role(&call.callee, None, ctx).is_some(),
        Some(Expression::ObjectExpression(object)) => {
            let fields = || object.properties.iter().map(config_field);
            fields().any(|field| field.is_some_and(|(name, _)| name == "test"))
                || (!object.properties.is_empty()
                    && fields().all(|field| {
                        field.is_some_and(|(name, is_list)| {
                            let name = name.as_str();
                            name == "plugins"
                                || (!is_list
                                    && (ROOT_FIELDS.contains(&name)
                                        || CONFIG_FIELDS.contains(&name)))
                        })
                    }))
        }
        _ => false,
    }
}

/// The name of a field, and whether its value is a list.
fn config_field(property: &ObjectPropertyKind<'_>) -> Option<(String, bool)> {
    let ObjectPropertyKind::ObjectProperty(property) = property else {
        return None;
    };
    let key = shared::property_key_name(&property.key)?;
    Some((key, is_list(&property.value)))
}

fn is_list(value: &Expression<'_>) -> bool {
    matches!(unwrap_ts_wrappers(value), Expression::ArrayExpression(_))
}
