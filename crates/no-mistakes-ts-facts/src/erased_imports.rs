//! Modules that a TypeScript file imports without `type` and uses only as types.
//!
//! TypeScript removes such an import from its output, so the module needs no
//! runtime file. The walk compares names and not bindings: a name that is read as
//! a value anywhere, even as a shadowing local, keeps its import.

mod aliases;
mod emit;
mod metadata;
pub use emit::EmitOptions;

use crate::fx::FxHashSet;
use oxc_ast::ast::{
    ExportNamedDeclaration, ExportSpecifier, IdentifierReference, ImportDeclaration,
    ImportDeclarationSpecifier, Program, Statement, TSClassImplements, TSInterfaceDeclaration,
    TSType,
};
use oxc_ast_visit::{walk, Visit};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Default)]
pub struct Candidates {
    modules: BTreeMap<String, Vec<String>>,
    implicit: Implicit,
}

#[derive(Debug, Clone, Default)]
struct Implicit {
    pragmas: Option<Box<EmitOptions>>,
    jsx: bool,
    fragment: bool,
    metadata: metadata::Names,
}

impl Candidates {
    pub fn erased(&self, specifier: &str, emit: &EmitOptions) -> bool {
        if emit.verbatim == Some(true) {
            return false;
        }
        let mut overridden;
        let emit = if let Some(pragmas) = &self.implicit.pragmas {
            overridden = emit.clone();
            overridden.overlay((**pragmas).clone());
            &overridden
        } else {
            emit
        };
        self.modules.get(specifier).is_some_and(|names| {
            names.iter().all(|name| {
                !(self.implicit.jsx && emit.factory_uses(name, self.implicit.fragment)
                    || emit.metadata() && self.implicit.metadata.contains(name, emit))
            })
        })
    }
}

/// Collect only when a resolve check requested this projection.
pub fn for_plan(program: &Program<'_>, requested: bool) -> Candidates {
    if requested {
        collect(program)
    } else {
        Candidates::default()
    }
}

/// Specifiers whose imported names, over all their declarations, are never used
/// as a value.
pub fn collect(program: &Program<'_>) -> Candidates {
    // JavaScript output keeps an import that nothing uses.
    if !program.source_type.is_typescript() {
        return Candidates::default();
    }
    let mut imported: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    // Loaded at runtime, whatever another import of the same module does.
    let mut aliases = aliases::Aliases::default();
    let mut loaded = BTreeSet::new();
    for statement in &program.body {
        match statement {
            Statement::TSImportEqualsDeclaration(import) if !import.import_kind.is_type() => {
                if let oxc_ast::ast::TSModuleReference::ExternalModuleReference(reference) =
                    &import.module_reference
                {
                    imported
                        .entry(crate::ast::js_literal(&reference.expression).into_owned())
                        .or_default()
                        .push(import.id.name.as_str());
                } else {
                    aliases.record(import);
                }
            }
            Statement::ImportDeclaration(import) if !import.import_kind.is_type() => {
                let specifier = crate::ast::js_literal(&import.source).into_owned();
                if import.specifiers.iter().flatten().next().is_none() {
                    loaded.insert(specifier);
                } else {
                    imported
                        .entry(specifier)
                        .or_default()
                        .extend(value_names(import));
                }
            }
            Statement::ExportFromDeclaration(export) if !export.export_kind.is_type() => {
                loaded.insert(crate::ast::js_literal(&export.source).into_owned());
            }
            Statement::ExportAllDeclaration(export) if !export.export_kind.is_type() => {
                loaded.insert(crate::ast::js_literal(&export.source).into_owned());
            }
            _ => {}
        }
    }
    aliases.expand(&mut imported);
    let mut unused = Unused(
        imported.values().flatten().copied().collect(),
        Implicit::default(),
    );
    for statement in &program.body {
        if !aliases.contains(statement) {
            unused.visit_statement(statement);
        }
    }
    if unused.1.jsx {
        unused.1.pragmas = EmitOptions::pragmas(program);
    }
    imported.retain(|specifier, names| {
        !names.is_empty()
            && !loaded.contains(specifier)
            && names.iter().all(|name| unused.0.contains(name))
    });
    Candidates {
        modules: imported
            .into_iter()
            .map(|(key, names)| (key, names.into_iter().map(str::to_owned).collect()))
            .collect(),
        implicit: unused.1,
    }
}

/// Local names of an import declaration, without those marked `type`.
fn value_names<'a>(import: &'a ImportDeclaration<'_>) -> impl Iterator<Item = &'a str> {
    let specifiers = import.specifiers.iter().flatten();
    specifiers.filter_map(|specifier| {
        let type_only = matches!(specifier, ImportDeclarationSpecifier::ImportSpecifier(named)
            if named.import_kind.is_type());
        (!type_only).then(|| specifier.local().name.as_str())
    })
}

/// Imported names that no value position has read so far.
struct Unused<'n>(FxHashSet<&'n str>, Implicit);

impl<'a> Visit<'a> for Unused<'_> {
    fn visit_class(&mut self, class: &oxc_ast::ast::Class<'a>) {
        metadata::collect(class, &mut self.1.metadata);
        walk::walk_class(self, class);
    }

    fn visit_jsx_element(&mut self, element: &oxc_ast::ast::JSXElement<'a>) {
        self.1.jsx = true;
        walk::walk_jsx_element(self, element);
    }

    fn visit_jsx_fragment(&mut self, fragment: &oxc_ast::ast::JSXFragment<'a>) {
        self.1.jsx = true;
        self.1.fragment = true;
        walk::walk_jsx_fragment(self, fragment);
    }

    fn visit_statement(&mut self, statement: &Statement<'a>) {
        if !self.0.is_empty() {
            walk::walk_statement(self, statement);
        }
    }

    fn visit_identifier_reference(&mut self, identifier: &IdentifierReference<'a>) {
        self.0.remove(identifier.name.as_str());
    }

    fn visit_export_named_declaration(&mut self, export: &ExportNamedDeclaration<'a>) {
        if !export.export_kind.is_type() {
            walk::walk_export_named_declaration(self, export);
        }
    }

    fn visit_export_specifier(&mut self, specifier: &ExportSpecifier<'a>) {
        if !specifier.export_kind.is_type() {
            walk::walk_export_specifier(self, specifier);
        }
    }

    fn visit_ts_type(&mut self, _: &TSType<'a>) {}
    fn visit_ts_interface_declaration(&mut self, _: &TSInterfaceDeclaration<'a>) {}
    fn visit_ts_class_implements(&mut self, _: &TSClassImplements<'a>) {}
}

#[cfg(test)]
#[path = "erased_imports_tests.rs"]
mod tests;
