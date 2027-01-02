//! The components a module declares, imports and exports.

use super::definition::{self, Definition, Value};
use super::facts::{Export, FileControls};
use no_mistakes_core::ast::{js_literal, module_export_name};
use no_mistakes_core::fx::FxHashSet;
use oxc_ast::ast::{
    BindingIdentifier, BindingPattern, Declaration, ExportDefaultDeclarationKind,
    ImportDeclarationSpecifier, Statement, VariableDeclaration,
};
use oxc_semantic::Scoping;

fn declaration<'s, 'a>(
    declaration: &'s Declaration<'a>,
    scoping: Option<&Scoping>,
    facts: &mut FileControls,
    followed: &mut FxHashSet<u32>,
) -> Option<Definition<'s, 'a>> {
    super::labels::exported(declaration, facts);
    match declaration {
        Declaration::FunctionDeclaration(f) => {
            let name = f.id.as_ref()?.name.as_str();
            export(facts, name, Export::Local(name.to_owned()));
            Some(definition::function(name, f))
        }
        Declaration::VariableDeclaration(declared) => {
            let name = single_binding(declared)?.name.as_str();
            export(facts, name, Export::Local(name.to_owned()));
            variable(declared, scoping, facts, followed)
        }
        _ => None,
    }
}

fn single_binding<'s, 'a>(
    declared: &'s VariableDeclaration<'a>,
) -> Option<&'s BindingIdentifier<'a>> {
    let [declarator] = declared.declarations.as_slice() else {
        return None;
    };
    let BindingPattern::BindingIdentifier(id) = &declarator.id else {
        return None;
    };
    Some(id)
}

fn variable<'s, 'a>(
    declared: &'s VariableDeclaration<'a>,
    scoping: Option<&Scoping>,
    facts: &mut FileControls,
    followed: &mut FxHashSet<u32>,
) -> Option<Definition<'s, 'a>> {
    let id = single_binding(declared)?;
    let name = id.name.as_str();
    let init = declared.declarations.first()?.init.as_ref()?;
    let found = definition::value(init)?;
    if matches!(
        init.get_inner_expression(),
        oxc_ast::ast::Expression::CallExpression(_)
    ) {
        facts.opaque.insert(name.to_owned());
    }
    let traceable = (name == "default" || name.starts_with(|c: char| c.is_uppercase()))
        && scoping.is_none_or(|s| !s.symbol_is_mutated(id.symbol_id()));
    definition::declare(name, found, traceable, facts, followed)
}

fn export(facts: &mut FileControls, name: &str, export: Export) {
    facts.exports.insert(name.to_owned(), export);
}

/// Record the module shape of `statement` and return the function it declares.
pub(super) fn read<'s, 'a>(
    statement: &'s Statement<'a>,
    scoping: Option<&Scoping>,
    facts: &mut FileControls,
    followed: &mut FxHashSet<u32>,
) -> Option<Definition<'s, 'a>> {
    match statement {
        Statement::ImportDeclaration(import) => {
            for specifier in import.specifiers.iter().flatten() {
                let (local, imported) = match specifier {
                    ImportDeclarationSpecifier::ImportSpecifier(named) => {
                        (&named.local, module_export_name(&named.imported))
                    }
                    ImportDeclarationSpecifier::ImportDefaultSpecifier(default) => {
                        (&default.local, "default".into())
                    }
                    ImportDeclarationSpecifier::ImportNamespaceSpecifier(namespace) => {
                        (&namespace.local, "*".into())
                    }
                };
                if import.import_kind.is_type()
                    || matches!(specifier, ImportDeclarationSpecifier::ImportSpecifier(named) if named.import_kind.is_type())
                {
                    facts.opaque.insert(local.name.to_string());
                }
                let source = js_literal(&import.source).into_owned();
                let binding = (source, imported.into_owned());
                facts.imports.insert(local.name.to_string(), binding);
            }
            None
        }
        Statement::ExportAllDeclaration(all) => {
            let source = js_literal(&all.source).into_owned();
            match &all.exported {
                Some(name) => export(facts, &module_export_name(name), Export::Namespace(source)),
                None => facts.stars.push(source),
            }
            None
        }
        Statement::ExportNamedDeclaration(named) => {
            for specifier in &named.specifiers {
                if named.export_kind.is_type() || specifier.export_kind.is_type() {
                    facts
                        .opaque
                        .insert(module_export_name(&specifier.exported).into_owned());
                }
                let local = module_export_name(&specifier.local).into_owned();
                let exported = module_export_name(&specifier.exported);
                export(facts, &exported, Export::Local(local));
            }
            None
        }
        Statement::ExportFromDeclaration(from) => {
            for specifier in &from.specifiers {
                if from.export_kind.is_type() || specifier.export_kind.is_type() {
                    facts
                        .opaque
                        .insert(module_export_name(&specifier.exported).into_owned());
                }
                let local = module_export_name(&specifier.local).into_owned();
                let exported = module_export_name(&specifier.exported);
                let source = js_literal(&from.source).into_owned();
                export(facts, &exported, Export::From(source, local));
            }
            None
        }
        Statement::ExportDeclaration(e) => declaration(&e.declaration, scoping, facts, followed),
        Statement::FunctionDeclaration(f) => {
            Some(definition::function(f.id.as_ref()?.name.as_str(), f))
        }
        Statement::VariableDeclaration(declared) => variable(declared, scoping, facts, followed),
        Statement::ExportDefaultDeclaration(e) => match &e.declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(f) => {
                let name = f.id.as_ref().map_or("default", |id| id.name.as_str());
                export(facts, "default", Export::Local(name.to_owned()));
                Some(definition::function(name, f))
            }
            other => {
                let expr = other.as_expression()?;
                let found = definition::value(expr)?;
                if matches!(
                    expr.get_inner_expression(),
                    oxc_ast::ast::Expression::CallExpression(_)
                ) {
                    facts.opaque.insert("default".to_owned());
                }
                let name = match &found {
                    Value::Alias(local) => local.name.as_str(),
                    Value::Function(..) => "default",
                };
                export(facts, "default", Export::Local(name.to_owned()));
                definition::declare(name, found, true, facts, followed)
            }
        },
        _ => None,
    }
}
