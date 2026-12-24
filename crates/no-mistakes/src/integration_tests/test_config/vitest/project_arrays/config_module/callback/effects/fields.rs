//! Config fields that a statement can change without changing which tests run.
use super::{calls, Ctx};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::shared;
use oxc_ast::ast::{Expression, ObjectProperty, ObjectPropertyKind, StaticMemberExpression};

const ROOT_FIELDS: &[&str] = &[
    "build",
    "css",
    "define",
    "esbuild",
    "optimizeDeps",
    "plugins",
    "server",
];

/// Other Vite fields. Their names are too common to say that an object is a config.
const CONFIG_FIELDS: &[&str] = &[
    "appType",
    "assetsInclude",
    "base",
    "cacheDir",
    "clearScreen",
    "customLogger",
    "dev",
    "envDir",
    "envPrefix",
    "environments",
    "experimental",
    "future",
    "html",
    "json",
    "legacy",
    "logLevel",
    "mode",
    "oxc",
    "preview",
    "publicDir",
    "resolve",
    "ssr",
    "worker",
];

const TEST_FIELDS: &[&str] = &[
    "alias",
    "allowOnly",
    "api",
    "attachmentsDir",
    "bail",
    "cache",
    "chaiConfig",
    "clearMocks",
    "coverage",
    "css",
    "dangerouslyIgnoreUnhandledErrors",
    "deps",
    "diff",
    "disableConsoleIntercept",
    "env",
    "environment",
    "environmentOptions",
    "execArgv",
    "expandSnapshotDiff",
    "expect",
    "experimental",
    "fakeTimers",
    "fileParallelism",
    "globals",
    "hideSkippedTests",
    "hookTimeout",
    "includeTaskLocation",
    "inspect",
    "inspectBrk",
    "isolate",
    "logHeapUsage",
    "maxConcurrency",
    "maxWorkers",
    "minWorkers",
    "mockReset",
    "onConsoleLog",
    "onStackTrace",
    "onUnhandledError",
    "open",
    "outputFile",
    "passWithNoTests",
    "pool",
    "poolOptions",
    "printConsoleTrace",
    "provide",
    "reporters",
    "resolveSnapshotPath",
    "restoreMocks",
    "retry",
    "sequence",
    "server",
    "silent",
    "slowTestThreshold",
    "snapshotEnvironment",
    "snapshotFormat",
    "snapshotSerializers",
    "teardownTimeout",
    "testTimeout",
    "ui",
    "unstubEnvs",
    "unstubGlobals",
    "update",
    "vmMemoryLimit",
    "watch",
    "watchTriggerPatterns",
];

/// `console.log(config)` and `JSON.stringify(config)` only read their arguments.
pub(super) fn only_reads(callee: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    matches!(callee, Expression::StaticMemberExpression(member)
        if ["console", "JSON"].into_iter().any(|name| member.object.is_specific_id(name)
            && !ctx.bindings.contains_key(name)
            && !ctx.imports.contains_key(name)))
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
pub(super) fn keeps_tests(value: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    matches!(unwrap_ts_wrappers(value), Expression::StaticMemberExpression(member)
        if member_keeps_tests(member, ctx))
}

/// Unknown fields return `false`: `presets.unit` may be the `include` of a project.
pub(super) fn member_keeps_tests(member: &StaticMemberExpression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    let mut path = vec![member.property.name.as_str()];
    let mut object = unwrap_ts_wrappers(&member.object);
    while let Expression::StaticMemberExpression(member) = object {
        path.push(member.property.name.as_str());
        object = unwrap_ts_wrappers(&member.object);
    }
    let Expression::Identifier(config) = object else {
        return false;
    };
    path.reverse();
    match path.as_slice() {
        ["test", field, ..] => TEST_FIELDS.contains(field),
        [field, ..] => {
            ROOT_FIELDS.contains(field)
                || (CONFIG_FIELDS.contains(field) && holds_config(config.name.as_str(), ctx))
        }
        [] => false,
    }
}

/// Whether a local name holds a config: an object with `test`, or `defineConfig(...)`.
fn holds_config(name: &str, ctx: &Ctx<'_, '_>) -> bool {
    match ctx
        .bindings
        .get(name)
        .map(|value| unwrap_ts_wrappers(value))
    {
        Some(Expression::CallExpression(call)) => calls::role(&call.callee, None, ctx).is_some(),
        Some(Expression::ObjectExpression(object)) => object.properties.iter().any(|property| {
            matches!(property, ObjectPropertyKind::ObjectProperty(property)
                if shared::property_key_name(&property.key).as_deref() == Some("test"))
        }),
        _ => false,
    }
}
