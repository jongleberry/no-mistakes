//! The components a module declares, imports and exports.

use super::bindings::Body;
use super::facts::{Export, FileControls};
use crate::ast::js_literal;
use oxc_ast::ast::{
    Argument, ArrowFunctionBody, BindingPattern, Declaration, ExportDefaultDeclarationKind, Expression,
    FormalParameters, Function, FunctionBody, ImportDeclarationSpecifier, Statement,
};

/// A function that JSX can render by `name`.
pub(super) struct Definition<'s, 'a> {
    pub(super) name: String,
    pub(super) params: &'s FormalParameters<'a>,
    pub(super) body: Body<'s, 'a>,
}

enum Value<'s, 'a> {
    Function(&'s FormalParameters<'a>, Body<'s, 'a>),
    Alias(&'s str),
}

/// See through `memo(…)` and `forwardRef(…)`.
fn value<'s, 'a>(expression: &'s Expression<'a>) -> Option<Value<'s, 'a>> {
    match expression.get_inner_expression() {
        Expression::ArrowFunctionExpression(f) => {
            let body = match &f.body {
                ArrowFunctionBody::FunctionBody(block) => Body::Block(block),
                expression => expression
                    .as_expression()
                    .map_or(Body::Missing, Body::Expression),
            };
            Some(Value::Function(&f.params, body))
        }
        Expression::FunctionExpression(f) => {
            Some(Value::Function(&f.params, block(f.body.as_deref())))
        }
        Expression::Identifier(id) => Some(Value::Alias(id.name.as_str())),
        Expression::CallExpression(call) => {
            let callee = match &call.callee {
                Expression::Identifier(id) => id.name.as_str(),
                Expression::StaticMemberExpression(member) => member.property.name.as_str(),
                _ => return None,
            };
            if !matches!(callee, "memo" | "forwardRef") {
                return None;
            }
            value(call.arguments.first().and_then(Argument::as_expression)?)
        }
        _ => None,
    }
}

fn declare<'s, 'a>(
    name: &str,
    found: Value<'s, 'a>,
    facts: &mut FileControls,
) -> Option<Definition<'s, 'a>> {
    match found {
        Value::Function(params, body) => Some(Definition {
            name: name.to_owned(),
            params,
            body,
        }),
        Value::Alias(local) => {
            if local != name {
                facts.aliases.insert(name.to_owned(), local.to_owned());
            }
            None
        }
    }
}

fn function<'s, 'a>(name: &str, f: &'s Function<'a>) -> Definition<'s, 'a> {
    Definition {
        name: name.to_owned(),
        params: &f.params,
        body: block(f.body.as_deref()),
    }
}

fn block<'s, 'a>(body: Option<&'s FunctionBody<'a>>) -> Body<'s, 'a> {
    body.map_or(Body::Missing, Body::Block)
}

fn declaration<'s, 'a>(
    declaration: &'s Declaration<'a>,
    exported: bool,
    facts: &mut FileControls,
) -> Option<Definition<'s, 'a>> {
    let (name, found) = match declaration {
        Declaration::FunctionDeclaration(f) => {
            let name = f.id.as_ref()?.name.as_str();
            (name, Value::Function(&f.params, block(f.body.as_deref())))
        }
        Declaration::VariableDeclaration(variable) => {
            let [declarator] = variable.declarations.as_slice() else {
                return None;
            };
            let BindingPattern::BindingIdentifier(id) = &declarator.id else {
                return None;
            };
            (id.name.as_str(), value(declarator.init.as_ref()?)?)
        }
        _ => return None,
    };
    if exported {
        export(facts, name, Export::Local(name.to_owned()));
    }
    declare(name, found, facts)
}

fn export(facts: &mut FileControls, name: &str, export: Export) {
    facts.exports.insert(name.to_owned(), export);
}

/// Record the module shape of `statement` and return the function it declares.
pub(super) fn read<'s, 'a>(
    statement: &'s Statement<'a>,
    facts: &mut FileControls,
) -> Option<Definition<'s, 'a>> {
    match statement {
        Statement::ImportDeclaration(import) => {
            for specifier in import.specifiers.iter().flatten() {
                let (local, imported) = match specifier {
                    ImportDeclarationSpecifier::ImportSpecifier(named) => {
                        (&named.local, crate::ast::module_export_name(&named.imported))
                    }
                    ImportDeclarationSpecifier::ImportDefaultSpecifier(default) => {
                        (&default.local, "default".into())
                    }
                    ImportDeclarationSpecifier::ImportNamespaceSpecifier(namespace) => {
                        (&namespace.local, "*".into())
                    }
                };
                let source = js_literal(&import.source).into_owned();
                let binding = (source, imported.into_owned());
                facts.imports.insert(local.name.to_string(), binding);
            }
            None
        }
        Statement::ExportAllDeclaration(all) => {
            if all.exported.is_none() {
                facts.stars.push(js_literal(&all.source).into_owned());
            }
            None
        }
        Statement::ExportNamedDeclaration(named) => {
            for specifier in &named.specifiers {
                let local = crate::ast::module_export_name(&specifier.local).into_owned();
                let exported = crate::ast::module_export_name(&specifier.exported);
                export(facts, &exported, Export::Local(local));
            }
            None
        }
        Statement::ExportFromDeclaration(from) => {
            for specifier in &from.specifiers {
                let local = crate::ast::module_export_name(&specifier.local).into_owned();
                let exported = crate::ast::module_export_name(&specifier.exported);
                let source = js_literal(&from.source).into_owned();
                export(facts, &exported, Export::From(source, local));
            }
            None
        }
        Statement::ExportDeclaration(e) => declaration(&e.declaration, true, facts),
        Statement::FunctionDeclaration(f) => Some(function(f.id.as_ref()?.name.as_str(), f)),
        Statement::VariableDeclaration(variable) => {
            let [declarator] = variable.declarations.as_slice() else {
                return None;
            };
            let BindingPattern::BindingIdentifier(id) = &declarator.id else {
                return None;
            };
            declare(id.name.as_str(), value(declarator.init.as_ref()?)?, facts)
        }
        Statement::ExportDefaultDeclaration(e) => match &e.declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(f) => {
                let name = f.id.as_ref().map_or("default", |id| id.name.as_str());
                export(facts, "default", Export::Local(name.to_owned()));
                Some(function(name, f))
            }
            other => {
                let found = value(other.as_expression()?)?;
                let name = match &found {
                    Value::Alias(local) => *local,
                    Value::Function(..) => "default",
                };
                export(facts, "default", Export::Local(name.to_owned()));
                declare(name, found, facts)
            }
        },
        _ => None,
    }
}
