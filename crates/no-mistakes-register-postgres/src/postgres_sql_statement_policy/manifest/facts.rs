use super::derive_support::{const_init, ConstInit};
use super::object_values::ObjectValuesCall;
use super::object_values_spans::safe_object_values_spans;
use no_mistakes_core::codebase::postgres::manifest_mutation::propagated_names;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    BindingPattern, Declaration, Expression, ImportDeclarationSpecifier, Program, Statement,
    VariableDeclaration, VariableDeclarationKind,
};
use oxc_semantic::SemanticBuilder;
use std::collections::{HashMap, HashSet};

#[derive(Clone)]
pub(super) enum Item {
    Literal(String),
    Spread(String),
    ObjectValuesFlat(ObjectValuesCall),
}

pub(super) enum Export {
    Local(String),
    Reexport,
}

/// Owned top-level facts of one module, so resolution never holds a parse tree.
#[derive(Default)]
pub(super) struct Facts {
    /// `const` bindings, each with its classified initializer.
    pub consts: HashMap<String, ConstInit>,
    pub mutated: HashSet<String>,
    pub mutated_globals: HashSet<String>,
    /// Local name to (specifier, imported name).
    pub imports: HashMap<String, (String, String)>,
    pub exports: HashMap<String, Export>,
}

pub(super) fn extract(program: &Program<'_>) -> Facts {
    let semantic = SemanticBuilder::new().build(program).semantic;
    let scoping = semantic.scoping();
    let safe_spans = safe_object_values_spans(program, scoping);
    let mutations = propagated_names(program, scoping, safe_spans);
    let mut facts = Facts {
        mutated: mutations.mutated,
        mutated_globals: mutations.mutated_globals,
        ..Facts::default()
    };
    for statement in &program.body {
        match statement {
            Statement::VariableDeclaration(decl) => {
                note_declaration(decl, &mut facts, false, scoping);
            }
            Statement::ImportDeclaration(import) if !import.import_kind.is_type() => {
                let source = no_mistakes_core::ast::js_literal(&import.source).into_owned();
                for specifier in import.specifiers.iter().flatten() {
                    if let ImportDeclarationSpecifier::ImportDefaultSpecifier(s) = specifier {
                        facts
                            .imports
                            .insert(s.local.name.to_string(), (source.clone(), "default".into()));
                    } else if let ImportDeclarationSpecifier::ImportSpecifier(s) = specifier {
                        if !s.import_kind.is_type() {
                            let imported = no_mistakes_core::ast::module_export_name(&s.imported);
                            facts.imports.insert(
                                s.local.name.to_string(),
                                (source.clone(), imported.into_owned()),
                            );
                        }
                    }
                }
            }
            Statement::ExportDefaultDeclaration(export) => {
                if let Some(Expression::Identifier(id)) =
                    export.declaration.as_expression().map(unwrap_ts_wrappers)
                {
                    facts
                        .exports
                        .insert("default".into(), Export::Local(id.name.to_string()));
                }
            }
            Statement::ExportDeclaration(export) => {
                if let Declaration::VariableDeclaration(decl) = &export.declaration {
                    note_declaration(decl, &mut facts, true, scoping);
                }
            }
            Statement::ExportNamedDeclaration(export) if !export.export_kind.is_type() => {
                for s in export
                    .specifiers
                    .iter()
                    .filter(|s| !s.export_kind.is_type())
                {
                    let local = no_mistakes_core::ast::module_export_name(&s.local).into_owned();
                    let exported =
                        no_mistakes_core::ast::module_export_name(&s.exported).into_owned();
                    facts.exports.insert(exported, Export::Local(local));
                }
            }
            Statement::ExportFromDeclaration(export) if !export.export_kind.is_type() => {
                for s in export
                    .specifiers
                    .iter()
                    .filter(|s| !s.export_kind.is_type())
                {
                    let exported =
                        no_mistakes_core::ast::module_export_name(&s.exported).into_owned();
                    facts.exports.insert(exported, Export::Reexport);
                }
            }
            _ => {}
        }
    }
    facts
}

fn note_declaration(
    decl: &VariableDeclaration<'_>,
    facts: &mut Facts,
    exported: bool,
    scoping: &oxc_semantic::Scoping,
) {
    for declarator in &decl.declarations {
        let BindingPattern::BindingIdentifier(id) = &declarator.id else {
            continue;
        };
        let name = id.name.to_string();
        if decl.kind != VariableDeclarationKind::Const {
            continue;
        }
        if let Some(init) = &declarator.init {
            facts.consts.insert(name.clone(), const_init(init, scoping));
        }
        if exported {
            facts.exports.insert(name.clone(), Export::Local(name));
        }
    }
}

#[cfg(test)]
#[path = "facts_tests.rs"]
mod tests;
