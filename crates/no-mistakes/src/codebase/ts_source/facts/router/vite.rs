use super::vite_bindings::{
    collect_bindings, collect_define_config, has_remix_import, is_define_config_call, is_mutated,
    resolve_ref, RemixBindings,
};
use super::vite_reach::ReachGraph;
use oxc_ast::ast::{
    ArrayExpressionElement, AssignmentTarget, CallExpression, ExportDefaultDeclarationKind,
    Expression, Function, ObjectPropertyKind, Program, Statement,
};
use oxc_semantic::{Scoping, SemanticBuilder, SemanticBuilderReturn};

pub(super) enum DefaultExport<'a> {
    Expr(&'a Expression<'a>),
    Func(&'a Function<'a>),
}

fn find_default<'a>(program: &'a Program<'a>) -> Option<DefaultExport<'a>> {
    program.body.iter().find_map(|stmt| match stmt {
        Statement::ExportDefaultDeclaration(d) => match &d.declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(f) => Some(DefaultExport::Func(f)),
            _ => d.declaration.as_expression().map(DefaultExport::Expr),
        },
        Statement::ExpressionStatement(s) => {
            let Expression::AssignmentExpression(a) = &s.expression else {
                return None;
            };
            let AssignmentTarget::StaticMemberExpression(m) = &a.left else {
                return None;
            };
            (m.object.is_specific_id("module") && m.property.name == "exports")
                .then_some(DefaultExport::Expr(&a.right))
        }
        _ => None,
    })
}

fn mark_unknown(config: &mut super::Config) -> Option<()> {
    config.remix_plugin = true;
    config.directory = super::Directory::Unknown;
    config.incomplete = true;
    Some(())
}

fn direct_remix_call<'a>(
    expr: &'a Expression<'a>,
    scoping: &Scoping,
    bindings: &RemixBindings,
) -> Option<&'a CallExpression<'a>> {
    let Expression::CallExpression(call) = expr.get_inner_expression() else {
        return None;
    };
    match call.callee.get_inner_expression() {
        Expression::Identifier(id) => {
            let sym = resolve_ref(scoping, id)?;
            (bindings.named.contains(&sym) && !is_mutated(scoping, sym)).then_some(call)
        }
        Expression::StaticMemberExpression(m) if m.property.name == "vitePlugin" => {
            let Expression::Identifier(id) = m.object.get_inner_expression() else {
                return None;
            };
            let sym = resolve_ref(scoping, id)?;
            (bindings.namespaces.contains(&sym) && !is_mutated(scoping, sym)).then_some(call)
        }
        _ => None,
    }
}

fn parse_direct_call(call: &CallExpression<'_>, config: &mut super::Config) {
    config.remix_plugin = true;
    match call.arguments.first() {
        None => config.flat.push(super::Flat::default()),
        Some(arg) => match arg.as_expression() {
            Some(expr) => {
                let mut flat = super::Flat::default();
                super::options::parse_config(expr.get_inner_expression(), &mut flat, config);
                config.flat.push(flat);
            }
            None => {
                config.directory = super::Directory::Unknown;
                config.incomplete = true;
            }
        },
    }
}

// Read direct Remix Vite plugin calls; leave unreadable Vite configs that use
// the Remix plugin uncertain instead of treating the config as absent.
pub(super) fn remix(
    program: &Program<'_>,
    semantic: Option<&SemanticBuilderReturn<'_>>,
    config: &mut super::Config,
) -> Option<()> {
    let default = find_default(program)?;
    if !has_remix_import(program) {
        return None;
    }
    let owned;
    let scoping = match semantic {
        Some(s) => s.semantic.scoping(),
        None => {
            owned = SemanticBuilder::new().build(program);
            owned.semantic.scoping()
        }
    };
    let bindings = collect_bindings(program, scoping);
    if bindings.is_empty() {
        return None;
    }
    let reach = ReachGraph::build(program, scoping, &bindings);
    if let DefaultExport::Expr(expr) = default {
        let define_cfg = collect_define_config(program);
        let object = match expr.get_inner_expression() {
            Expression::CallExpression(call)
                if is_define_config_call(call, scoping, &define_cfg) =>
            {
                call.arguments
                    .first()
                    .and_then(|a| a.as_expression())
                    .map(Expression::get_inner_expression)
            }
            inner => Some(inner),
        };
        if let Some(Expression::ObjectExpression(obj)) = object {
            let mut plugins_expr = None;
            let mut dynamic_override = false;
            for prop in &obj.properties {
                match prop {
                    ObjectPropertyKind::ObjectProperty(p)
                        if p.key.is_specific_static_name("plugins") =>
                    {
                        plugins_expr = Some(&p.value);
                        dynamic_override = false;
                    }
                    ObjectPropertyKind::ObjectProperty(p) if p.key.static_name().is_some() => {}
                    _ => dynamic_override = true,
                }
            }
            if !dynamic_override {
                let Some(plugins) = plugins_expr else {
                    return None;
                };
                if let Expression::ArrayExpression(items) = plugins.get_inner_expression() {
                    let mut direct = None;
                    let mut ambiguous = false;
                    for elem in &items.elements {
                        let maybe_call = elem
                            .as_expression()
                            .and_then(|e| direct_remix_call(e, scoping, &bindings));
                        if let Some(call) = maybe_call {
                            if direct.is_some() {
                                ambiguous = true;
                            } else {
                                direct = Some(call);
                            }
                        } else {
                            let child = match elem {
                                ArrayExpressionElement::SpreadElement(s) => Some(&s.argument),
                                _ => elem.as_expression(),
                            };
                            if child.is_some_and(|e| reach.expr_reaches_remix(e)) {
                                ambiguous = true;
                            }
                        }
                    }
                    if ambiguous {
                        return mark_unknown(config);
                    }
                    return match direct {
                        Some(call) => {
                            parse_direct_call(call, config);
                            Some(())
                        }
                        None => None,
                    };
                }
            }
        }
    }
    if reach.default_reaches_remix(&default) {
        return mark_unknown(config);
    }
    None
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "vite_tests.rs"]
mod tests;
