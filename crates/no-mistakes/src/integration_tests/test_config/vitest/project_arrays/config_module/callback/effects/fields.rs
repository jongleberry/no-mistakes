//! Config fields that a statement can change without changing which tests run.
use super::Ctx;
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::shared;
use oxc_ast::ast::{Expression, ObjectProperty, StaticMemberExpression};

const ROOT_FIELDS: &[&str] = &[
    "build",
    "css",
    "define",
    "esbuild",
    "optimizeDeps",
    "plugins",
    "server",
];

const TEST_FIELDS: &[&str] = &[
    "coverage",
    "env",
    "environment",
    "fileParallelism",
    "globals",
    "hookTimeout",
    "maxWorkers",
    "outputFile",
    "pool",
    "reporters",
    "retry",
    "silent",
    "testTimeout",
];

/// `console.log(config)` and the like only read their arguments.
pub(super) fn is_console(callee: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    matches!(callee, Expression::StaticMemberExpression(member)
        if member.object.is_specific_id("console")
            && !ctx.bindings.contains_key("console")
            && !ctx.imports.contains_key("console"))
}

/// `module.exports = config` and `exports.name = value` define the module.
pub(super) fn is_export(member: &StaticMemberExpression<'_>) -> bool {
    member.object.is_specific_id("exports")
        || (member.object.is_specific_id("module") && member.property.name == "exports")
}

/// Unread entries of an `exclude` list only keep the selection broader.
pub(in super::super) fn is_exclude_list(property: &ObjectProperty<'_>) -> bool {
    shared::property_key_name(&property.key).as_deref() == Some("exclude")
        && matches!(
            unwrap_ts_wrappers(&property.value),
            Expression::ArrayExpression(_)
        )
}

/// Whether this reads such a field of a local config, as in `config.test.reporters`.
pub(super) fn keeps_tests(value: &Expression<'_>) -> bool {
    matches!(unwrap_ts_wrappers(value), Expression::StaticMemberExpression(member)
        if member_keeps_tests(member))
}

/// Unknown fields return `false`: `presets.unit` may be the `include` of a project.
pub(super) fn member_keeps_tests(member: &StaticMemberExpression<'_>) -> bool {
    let mut path = vec![member.property.name.as_str()];
    let mut object = unwrap_ts_wrappers(&member.object);
    while let Expression::StaticMemberExpression(member) = object {
        path.push(member.property.name.as_str());
        object = unwrap_ts_wrappers(&member.object);
    }
    let Expression::Identifier(_) = object else {
        return false;
    };
    path.reverse();
    match path.as_slice() {
        ["test", field, ..] => TEST_FIELDS.contains(field),
        [field, ..] => ROOT_FIELDS.contains(field),
        [] => false,
    }
}
