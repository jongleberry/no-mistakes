use super::{shared, Ctx, ExprMap};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Expression, LogicalOperator, ObjectExpression, ObjectPropertyKind, SpreadElement,
};

/// Fields outside `test` that decide which tests a config owns.
pub(in crate::integration_tests::test_config::vitest::project_arrays) const ROOT_KEYS: &[&str] =
    &["test", "root", "extends"];
/// The same fields inside `test`.
pub(in crate::integration_tests::test_config::vitest::project_arrays) const TEST_KEYS: &[&str] = &[
    "name",
    "dir",
    "root",
    "extends",
    "typecheck",
    "benchmark",
    "include",
    "includeSource",
    "exclude",
    "projects",
    "setupFiles",
    "globalSetup",
];

/// Whether an unread spread can hold fields that select tests. A `test` or `root`
/// written after the spread replaces the spread's own.
pub(super) fn hides_fields(
    object: &ObjectExpression<'_>,
    index: usize,
    spread: &SpreadElement<'_>,
    ctx: &Ctx<'_, '_>,
) -> bool {
    if ctx.test_scope.is_nested() {
        return may_set(&spread.argument, TEST_KEYS, &ctx.bindings);
    }
    if !sets_later(object, index, "test") {
        return may_set(&spread.argument, ROOT_KEYS, &ctx.bindings);
    }
    hides_root(object, index, spread, ctx)
}

/// Whether an unread spread can hold a `root` that no later field settles.
pub(super) fn hides_root(
    object: &ObjectExpression<'_>,
    index: usize,
    spread: &SpreadElement<'_>,
    ctx: &Ctx<'_, '_>,
) -> bool {
    !sets_later(object, index, "root") && may_set(&spread.argument, &["root"], &ctx.bindings)
}

/// Whether an unread spread can replace the patterns that were read before it.
pub(super) fn replaces_fields(
    object: &ObjectExpression<'_>,
    index: usize,
    ctx: &Ctx<'_, '_>,
) -> bool {
    let kept = !ctx.test_scope.is_nested() && sets_later(object, index, "test");
    !kept && follows_fields(object, index, ctx)
}

fn sets_later(object: &ObjectExpression<'_>, index: usize, key: &str) -> bool {
    object.properties[index..].iter().any(|property| {
        matches!(property, ObjectPropertyKind::ObjectProperty(property)
            if shared::property_key_name(&property.key).as_deref() == Some(key))
    })
}

/// Whether an object given to a function holds a field that selects tests.
pub(in crate::integration_tests::test_config::vitest::project_arrays) fn selects_tests(
    object: &ObjectExpression<'_>,
    bindings: &ExprMap<'_>,
) -> bool {
    let sets_any = |keys| object_may_set(object, keys, bindings, bindings.len());
    sets_any(ROOT_KEYS) || sets_any(TEST_KEYS)
}

/// Whether a field that selects tests comes before this property.
pub(super) fn follows_fields(
    object: &ObjectExpression<'_>,
    index: usize,
    ctx: &Ctx<'_, '_>,
) -> bool {
    let keys = if ctx.test_scope.is_nested() {
        TEST_KEYS
    } else {
        ROOT_KEYS
    };
    object.properties[..index].iter().any(|property| {
        matches!(property, ObjectPropertyKind::ObjectProperty(property)
            if sets(shared::property_key_name(&property.key), keys))
    })
}

/// An ordinary imported preset need not declare any module. Only inspect
/// conditional spreads here, and let subsequent literal properties win.
pub(super) fn conditional_modules(
    options: &mut super::Options,
    spread: &SpreadElement<'_>,
    ctx: &Ctx<'_, '_>,
) {
    let value = shared::expression_value(&spread.argument, &ctx.bindings);
    if !ctx.test_scope.is_nested()
        || !matches!(
            unwrap_ts_wrappers(value),
            Expression::ConditionalExpression(_) | Expression::LogicalExpression(_)
        )
    {
        return;
    }
    for field in super::modules::FIELDS {
        let key = field.as_str();
        if may_set(value, &[key], &ctx.bindings) {
            let line =
                crate::codebase::ts_source::line_number(ctx.source, spread.span.start) as u32;
            let mut dependency = super::modules::declaration(field, ctx.path, line, None);
            dependency.conservative_specifiers =
                super::module_candidates::literals(value, key, ctx);
            options.modules.conditional(dependency);
        }
    }
}

/// Whether spreading this value can set one of the keys. A value that cannot be
/// followed can set all of them.
pub(in crate::integration_tests::test_config::vitest::project_arrays) fn may_set(
    value: &Expression<'_>,
    keys: &[&str],
    bindings: &ExprMap<'_>,
) -> bool {
    may_set_within(value, keys, bindings, bindings.len())
}

fn may_set_within(
    value: &Expression<'_>,
    keys: &[&str],
    bindings: &ExprMap<'_>,
    names_left: usize,
) -> bool {
    let may_set = |value| may_set_within(value, keys, bindings, names_left);
    match unwrap_ts_wrappers(value) {
        Expression::ConditionalExpression(choice) => {
            may_set(&choice.consequent) || may_set(&choice.alternate)
        }
        // A falsy left side of `&&` spreads nothing.
        Expression::LogicalExpression(logical) => {
            may_set(&logical.right)
                || (logical.operator != LogicalOperator::And && may_set(&logical.left))
        }
        Expression::NullLiteral(_) | Expression::BooleanLiteral(_) => false,
        Expression::Identifier(name) if name.name == "undefined" => false,
        Expression::Identifier(name) => match bindings.get(name.name.as_str()) {
            Some(bound) if names_left > 0 => may_set_within(bound, keys, bindings, names_left - 1),
            _ => true,
        },
        Expression::ObjectExpression(object) => object_may_set(object, keys, bindings, names_left),
        _ => true,
    }
}

fn object_may_set(
    object: &ObjectExpression<'_>,
    keys: &[&str],
    bindings: &ExprMap<'_>,
    names_left: usize,
) -> bool {
    object.properties.iter().any(|property| match property {
        ObjectPropertyKind::SpreadProperty(spread) => {
            may_set_within(&spread.argument, keys, bindings, names_left)
        }
        ObjectPropertyKind::ObjectProperty(property) => {
            sets(shared::property_key_name(&property.key), keys)
        }
        ObjectPropertyKind::MethodProperty(method) => {
            sets(shared::property_key_name(&method.key), keys)
        }
    })
}

fn sets(key: Option<String>, keys: &[&str]) -> bool {
    key.is_none_or(|key| keys.contains(&key.as_str()))
}
