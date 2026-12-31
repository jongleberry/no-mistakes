use super::{config_root::config_root, shared, Ctx};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::vitest::storybook::Plugin;
use oxc_ast::ast::Expression;

pub(super) fn read(value: &Expression<'_>, ctx: &Ctx<'_, '_>) -> Option<Box<Plugin>> {
    if !ctx
        .imports
        .values()
        .any(|binding| binding.source == "@storybook/addon-vitest/vitest-plugin")
    {
        return None;
    }
    let Expression::ArrayExpression(list) =
        unwrap_ts_wrappers(shared::expression_value(value, &ctx.bindings))
    else {
        return None;
    };
    list.elements
        .iter()
        .filter_map(|item| item.as_expression())
        .find_map(|item| {
            let Expression::CallExpression(call) =
                unwrap_ts_wrappers(shared::expression_value(item, &ctx.bindings))
            else {
                return None;
            };
            let Expression::Identifier(name) = unwrap_ts_wrappers(&call.callee) else {
                return None;
            };
            let binding = ctx.imports.get(name.name.as_str())?;
            if binding.imported != "storybookTest"
                || binding.source != "@storybook/addon-vitest/vitest-plugin"
            {
                return None;
            }
            let mut plugin = Plugin {
                config: ctx.path.to_owned(),
                directory: None,
                uncertain_tags: false,
            };
            if let Some(arg) = call.arguments.first() {
                let options = arg
                    .as_expression()
                    .and_then(|expr| super::expression_object(expr, &ctx.bindings));
                let Some(object) = options else {
                    return Some(Box::new(plugin));
                };
                let lookup =
                    |key| shared::property_lookup_deep(object, key, &ctx.bindings, &ctx.reassigned);
                use shared::PropertyLookup::{Missing, Value};
                plugin.uncertain_tags = !matches!(lookup("tags"), Missing);
                plugin.directory = match lookup("configDir") {
                    Value(expr) => config_root(expr, ctx).ok().flatten(),
                    Missing => Some(".storybook".into()),
                    _ => None,
                };
            } else {
                plugin.directory = Some(".storybook".into());
            }
            Some(Box::new(plugin))
        })
}
