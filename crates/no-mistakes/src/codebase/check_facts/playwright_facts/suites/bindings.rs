use no_mistakes_playwright::playwright_urls::computed::{KeyStatus, SuiteOptions};
use no_mistakes_playwright::playwright_urls::overrides_project_page;
mod forwarding;
mod keys;
mod receivers;
use keys::key_values;
use oxc_ast::ast::{
    BindingPattern, Declaration, Expression, ObjectPropertyKind, Program, Statement,
    VariableDeclaration,
};
use std::path::Path;

use super::layers::{LayerId, ObjectBinding};
mod writes;

pub(in super::super) type Bindings = std::collections::HashMap<String, Binding>;

pub(in super::super) enum Binding {
    Local(String),
    Override,
    Object(ObjectBinding),
    WrittenImport(std::collections::HashMap<Option<String>, super::resolve::writes::Write>),
    Factory(String, Option<Vec<String>>),
    Extended(String, Vec<super::layers::LayerDefinition>),
    ExtendedMember(String, String, Vec<super::layers::LayerDefinition>),
    Function {
        options: SuiteOptions,
        forwards: forwarding::Targets,
    },
}

pub(in super::super) fn bindings(
    program: &Program<'_>,
    scope: Option<&oxc_semantic::Scoping>,
    path: &Path,
) -> Bindings {
    let key_values = key_values(program);
    let keys = |value: &Expression<'_>, preset: bool| match value.get_inner_expression() {
        Expression::Identifier(id) if preset => Some(program.body.iter().any(|statement| {
            let Statement::ImportDeclaration(import) = statement else {
                return false;
            };
            matches!(
                import.source.value.as_str(),
                Some("@playwright/test" | "playwright/test")
            ) && import.specifiers.iter().flatten().any(|spec| {
                matches!(spec,
                    oxc_ast::ast::ImportDeclarationSpecifier::ImportSpecifier(spec)
                    if spec.local.name == id.name && spec.imported.name() == "devices")
            })
        })),
        _ if preset => None,
        Expression::Identifier(id) => key_values.get(id.name.as_str()).copied(),
        Expression::StringLiteral(key) => {
            key.value.as_str().map(|key| !overrides_project_page(key))
        }
        _ => None,
    };
    let mut result = Bindings::new();
    for statement in &program.body {
        let decl = match statement {
            Statement::ExportDeclaration(export) => &export.declaration,
            Statement::ExportDefaultDeclaration(export) => {
                match &export.declaration {
                    oxc_ast::ast::ExportDefaultDeclarationKind::FunctionDeclaration(f) => {
                        if f.id.is_none() || valid_function(f, scope) {
                            let name = f.id.as_ref().map_or("default", |id| id.name.as_str());
                            result.insert(
                                name.to_owned(),
                                receivers::function_binding(f, &keys, path),
                            );
                        }
                    }
                    expr => {
                        if let Some(
                            value @ (Expression::ArrowFunctionExpression(_)
                            | Expression::FunctionExpression(_)),
                        ) = expr.as_expression().map(Expression::get_inner_expression)
                        {
                            result.insert(
                                "default".to_owned(),
                                receivers::expression_binding(value, &keys, path),
                            );
                        }
                    }
                }
                continue;
            }
            _ => {
                let Some(decl) = statement.as_declaration() else {
                    continue;
                };
                decl
            }
        };
        if let Declaration::FunctionDeclaration(f) = decl {
            if let Some(id) = &f.id {
                if valid_function(f, scope) {
                    result.insert(
                        id.name.to_string(),
                        receivers::function_binding(f, &keys, path),
                    );
                }
            }
        }
        let Declaration::VariableDeclaration(vars) = decl else {
            continue;
        };
        if !vars.kind.is_const() {
            continue;
        }
        for var in &vars.declarations {
            let (BindingPattern::BindingIdentifier(id), Some(init)) = (&var.id, &var.init) else {
                continue;
            };
            if let Some(value) = binding(init.get_inner_expression(), &keys, path) {
                result.insert(id.name.to_string(), value);
            }
        }
    }
    forwarding::hooks(program, &mut result);
    if let Some(scope) = scope {
        writes::apply(program, &mut result, scope);
    }
    result
}

fn valid_function(
    function: &oxc_ast::ast::Function<'_>,
    scope: Option<&oxc_semantic::Scoping>,
) -> bool {
    if !receivers::is_receiver_factory(function) {
        return true;
    }
    let Some((id, scope)) = function.id.as_ref().zip(scope) else {
        return false;
    };
    let Some(symbol) = id.symbol_id.get() else {
        return false;
    };
    !scope.symbol_is_mutated(symbol) && scope.symbol_redeclarations(symbol).is_empty()
}

fn binding(expr: &Expression<'_>, keys: &KeyStatus<'_>, path: &Path) -> Option<Binding> {
    match expr {
        Expression::Identifier(id) => Some(Binding::Local(id.name.to_string())),
        Expression::ObjectExpression(object) => {
            let mut opaque = false;
            let mut options = SuiteOptions::Inherit;
            for prop in &object.properties {
                if let ObjectPropertyKind::ObjectProperty(prop) = prop {
                    if let Some(key) =
                        no_mistakes_ts_facts::syntax_helpers::static_property_key_name(&prop.key)
                    {
                        if key == "baseURL" {
                            options = writes::initializer(&prop.value);
                        } else if overrides_project_page(&key) {
                            return Some(Binding::Override);
                        }
                        continue;
                    }
                    if prop.key.as_expression().and_then(|key| keys(key, false)) == Some(true) {
                        continue;
                    }
                }
                opaque = true;
            }
            (!opaque).then_some(Binding::Object(ObjectBinding {
                may_replace_page: false,
                options,
                id: Some(LayerId::new(path, object.span.start)),
            }))
        }
        Expression::CallExpression(call) => calls::binding(call, keys, path),
        Expression::ArrowFunctionExpression(_) | Expression::FunctionExpression(_) => {
            Some(receivers::expression_binding(expr, keys, path))
        }
        _ => None,
    }
}

pub(in crate::codebase::check_facts) fn has_options(program: &Program<'_>) -> bool {
    keys::has_options(program) || receivers::has_factory_declaration(program)
}
mod calls;
