use super::super::{with_program_ctx, ImportBinding};
use super::dynamic_triggers::IdentifierReferences;
use crate::integration_tests::runner_config::{read_request_source, with_program};
use crate::integration_tests::test_config::shared_project_arrays::{
    imported_reexport, sourced_reexport,
};
use oxc_ast_visit::Visit;
use std::collections::BTreeSet;

use super::{
    config_root::{config_root, cwd_path},
    shared, Ctx,
};
use crate::codebase::ts_source::unwrap_ts_wrappers;
use crate::integration_tests::test_config::vitest::storybook::{Directory, Plugin};
use oxc_ast::ast::{ArrayExpressionElement, Expression};
use oxc_span::GetSpan;

pub(super) fn read(value: &Expression<'_>, ctx: &Ctx<'_, '_>) -> (Option<Vec<Plugin>>, bool) {
    let mut plugins = Vec::new();
    let mut unread = false;
    let mut pending = vec![value];
    // Shared bindings and cycles need only one visit per expression.
    let mut seen = BTreeSet::new();
    while let Some(item) = pending.pop() {
        let item = unwrap_ts_wrappers(shared::expression_value(item, &ctx.bindings));
        if !seen.insert((item.span().start, item.span().end)) {
            continue;
        }
        match item {
            Expression::ArrayExpression(list) => {
                for element in list.elements.iter().rev() {
                    if let ArrayExpressionElement::SpreadElement(spread) = element {
                        pending.push(&spread.argument);
                    } else if let Some(expr) = element.as_expression() {
                        pending.push(expr);
                    }
                }
            }
            Expression::ConditionalExpression(choice) => {
                pending.extend([&choice.alternate, &choice.consequent]);
            }
            Expression::LogicalExpression(logical) => {
                pending.extend([&logical.right, &logical.left]);
            }
            _ => {
                if let Some(plugin) = direct(item, ctx) {
                    plugins.push(plugin);
                } else if !unread {
                    unread = references_addon(item, ctx);
                }
            }
        }
    }
    ((!plugins.is_empty()).then_some(plugins), unread)
}

fn direct(item: &Expression<'_>, ctx: &Ctx<'_, '_>) -> Option<Plugin> {
    let Expression::CallExpression(call) = item else {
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
            return Some(plugin);
        };
        let lookup =
            |key| shared::property_lookup_deep(object, key, &ctx.bindings, &ctx.reassigned);
        use shared::PropertyLookup::{Missing, Value};
        plugin.uncertain_tags = !matches!(lookup("tags"), Missing);
        plugin.directory = match lookup("configDir") {
            Value(expr) => config_root(expr, ctx)
                .ok()
                .flatten()
                .map(Directory::Config)
                .or_else(|| cwd_path(expr, ctx).map(Directory::Cwd)),
            Missing => Some(Directory::Config(".storybook".into())),
            _ => None,
        };
    } else {
        plugin.directory = Some(Directory::Config(".storybook".into()));
    }
    Some(plugin)
}

// An indirect call cannot prove which configDir or filters the addon receives.
// Follow the entries themselves, not unrelated imports in the config.
fn references_addon(value: &Expression<'_>, ctx: &Ctx<'_, '_>) -> bool {
    let mut refs = IdentifierReferences::default();
    refs.visit_expression(value);
    references(refs.names, ctx, &mut BTreeSet::new())
}

type Visited = BTreeSet<(std::path::PathBuf, String)>;

fn references(mut pending: BTreeSet<String>, ctx: &Ctx<'_, '_>, visited: &mut Visited) -> bool {
    let mut seen = BTreeSet::new();
    while let Some(name) = pending.pop_first() {
        if !seen.insert(name.clone()) {
            continue;
        }
        if let Some(binding) = ctx.imports.get(&name) {
            if addon_import(binding, ctx, visited) {
                return true;
            }
        }
        let mut refs = IdentifierReferences::default();
        if let Some(value) = ctx.bindings.get(&name) {
            refs.visit_expression(value);
        }
        if let Some(body) = ctx.functions.get(&name) {
            refs.visit_function_body(body);
        }
        pending.extend(refs.names);
    }
    false
}

fn addon_import(binding: &ImportBinding, ctx: &Ctx<'_, '_>, visited: &mut Visited) -> bool {
    if binding.source == "@storybook/addon-vitest/vitest-plugin" {
        return true;
    }
    if visited.len() >= 64 || !binding.source.starts_with('.') {
        return false;
    }
    let Some(path) = ctx.resolver.resolve(&binding.source, ctx.path) else {
        return false;
    };
    if !visited.insert((path.clone(), binding.imported.clone())) {
        return false;
    }
    let Ok(source) = read_request_source(&path) else {
        return false;
    };
    with_program(&path, &source, |program, source| {
        with_program_ctx(program, source, &path, ctx.resolver, |local| {
            let name = &binding.imported;
            if let Some(next) = sourced_reexport(program, name)
                .or_else(|| imported_reexport(program, name, &local.imports, true))
            {
                return Ok(addon_import(&next, local, visited));
            }
            let mut refs = IdentifierReferences::default();
            if name == "default" {
                for statement in &program.body {
                    if let oxc_ast::ast::Statement::ExportDefaultDeclaration(export) = statement {
                        refs.visit_export_default_declaration(export);
                    }
                }
            } else {
                refs.names.insert(name.clone());
            }
            Ok(references(refs.names, local, visited))
        })
    })
    .flatten()
    .unwrap_or(false)
}
