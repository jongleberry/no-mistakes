//! The components a module declares, imports and exports.

use super::definition::{self, Definition, Value};
use super::facts::{Export, FileControls};
use crate::ast::{js_literal, module_export_name};
use crate::fx::FxHashSet;
use oxc_ast::ast::{
    BindingPattern, Declaration, ExportDefaultDeclarationKind, ImportDeclarationSpecifier,
    Statement, VariableDeclaration,
};

fn declaration<'s, 'a>(
    declaration: &'s Declaration<'a>,
    facts: &mut FileControls,
    followed: &mut FxHashSet<u32>,
) -> Option<Definition<'s, 'a>> {
    match declaration {
        Declaration::FunctionDeclaration(f) => {
            let name = f.id.as_ref()?.name.as_str();
            export(facts, name, Export::Local(name.to_owned()));
            Some(definition::function(name, f))
        }
        Declaration::VariableDeclaration(declared) => {
            let name = single_name(declared)?;
            export(facts, name, Export::Local(name.to_owned()));
            variable(declared, facts, followed)
        }
        _ => None,
    }
}

fn single_name<'s>(declared: &'s VariableDeclaration<'_>) -> Option<&'s str> {
    let [declarator] = declared.declarations.as_slice() else {
        return None;
    };
    let BindingPattern::BindingIdentifier(id) = &declarator.id else {
        return None;
    };
    Some(id.name.as_str())
}

fn variable<'s, 'a>(
    declared: &'s VariableDeclaration<'a>,
    facts: &mut FileControls,
    followed: &mut FxHashSet<u32>,
) -> Option<Definition<'s, 'a>> {
    let name = single_name(declared)?;
    let found = definition::value(declared.declarations.first()?.init.as_ref()?)?;
    definition::declare(name, found, facts, followed)
}

fn export(facts: &mut FileControls, name: &str, export: Export) {
    facts.exports.insert(name.to_owned(), export);
}

/// Record the module shape of `statement` and return the function it declares.
pub(super) fn read<'s, 'a>(
    statement: &'s Statement<'a>,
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
                let local = module_export_name(&specifier.local).into_owned();
                let exported = module_export_name(&specifier.exported);
                export(facts, &exported, Export::Local(local));
            }
            None
        }
        Statement::ExportFromDeclaration(from) => {
            for specifier in &from.specifiers {
                let local = module_export_name(&specifier.local).into_owned();
                let exported = module_export_name(&specifier.exported);
                let source = js_literal(&from.source).into_owned();
                export(facts, &exported, Export::From(source, local));
            }
            None
        }
        Statement::ExportDeclaration(e) => declaration(&e.declaration, facts, followed),
        Statement::FunctionDeclaration(f) => {
            Some(definition::function(f.id.as_ref()?.name.as_str(), f))
        }
        Statement::VariableDeclaration(declared) => variable(declared, facts, followed),
        Statement::ExportDefaultDeclaration(e) => match &e.declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(f) => {
                let name = f.id.as_ref().map_or("default", |id| id.name.as_str());
                export(facts, "default", Export::Local(name.to_owned()));
                Some(definition::function(name, f))
            }
            other => {
                let found = definition::value(other.as_expression()?)?;
                let name = match &found {
                    Value::Alias(local) => local.name.as_str(),
                    Value::Function(..) => "default",
                };
                export(facts, "default", Export::Local(name.to_owned()));
                definition::declare(name, found, facts, followed)
            }
        },
        _ => None,
    }
}
