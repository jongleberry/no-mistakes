use super::derive_support::{const_init, ConstInit};
use super::mutation::mutated_names;
use oxc_ast::ast::{
    BindingPattern, Declaration, ImportDeclarationSpecifier, Program, Statement,
    VariableDeclaration, VariableDeclarationKind,
};
use oxc_semantic::SemanticBuilder;
use std::collections::{HashMap, HashSet};

#[derive(Clone)]
pub(super) enum Item {
    Literal(String),
    Spread(String),
}

pub(super) enum Export {
    Local(String),
    Reexport,
}

/// Owned top-level facts of one module, so resolution never holds a parse tree.
#[derive(Default)]
pub(super) struct Facts {
    /// `const` bindings; `Invalid` when the initializer is not a closed array.
    pub consts: HashMap<String, ConstInit>,
    pub mutated: HashSet<String>,
    /// Local name to (specifier, imported name).
    pub imports: HashMap<String, (String, String)>,
    pub exports: HashMap<String, Export>,
}

pub(super) fn extract(program: &Program<'_>) -> Facts {
    let semantic = SemanticBuilder::new().build(program).semantic;
    let scoping = semantic.scoping();
    let mutations = mutated_names(program, scoping);
    let mut facts = Facts {
        mutated: mutations.mutated,
        ..Facts::default()
    };
    for statement in &program.body {
        match statement {
            Statement::VariableDeclaration(decl) => {
                note_declaration(decl, &mut facts, false, scoping);
            }
            Statement::ImportDeclaration(import) if !import.import_kind.is_type() => {
                let source = crate::ast::js_literal(&import.source).into_owned();
                for specifier in import.specifiers.iter().flatten() {
                    if let ImportDeclarationSpecifier::ImportDefaultSpecifier(s) = specifier {
                        facts
                            .imports
                            .insert(s.local.name.to_string(), (source.clone(), "default".into()));
                    } else if let ImportDeclarationSpecifier::ImportSpecifier(s) = specifier {
                        if !s.import_kind.is_type() {
                            let imported = crate::ast::module_export_name(&s.imported);
                            facts.imports.insert(
                                s.local.name.to_string(),
                                (source.clone(), imported.into_owned()),
                            );
                        }
                    }
                }
            }
            Statement::ExportDefaultDeclaration(export) => {
                if let oxc_ast::ast::ExportDefaultDeclarationKind::Identifier(id) =
                    &export.declaration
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
                for s in export.specifiers.iter().filter(|s| !s.export_kind.is_type()) {
                    let local = crate::ast::module_export_name(&s.local).into_owned();
                    let exported = crate::ast::module_export_name(&s.exported).into_owned();
                    facts.exports.insert(exported, Export::Local(local));
                }
            }
            Statement::ExportFromDeclaration(export) if !export.export_kind.is_type() => {
                for s in export.specifiers.iter().filter(|s| !s.export_kind.is_type()) {
                    let exported = crate::ast::module_export_name(&s.exported).into_owned();
                    facts.exports.insert(exported, Export::Reexport);
                }
            }
            _ => {}
        }
    }
    propagate_shared_mutations(&mut facts, mutations.shared);
    facts
}

/// A shallow copy or supported derivation can carry the same row objects as
/// the arrays it reads. A deep write through the copy therefore changes those
/// arrays too, even when the final manifest never loads the copy itself.
fn propagate_shared_mutations(facts: &mut Facts, shared: HashSet<String>) {
    // Traversal is tracked apart from `mutated`: a copy already disqualified
    // by a slot write still shares its other rows with its source, so the
    // walk must pass through it rather than stop at it.
    let mut visited = HashSet::new();
    let mut stack = shared.into_iter().collect::<Vec<_>>();
    while let Some(name) = stack.pop() {
        if !visited.insert(name.clone()) {
            continue;
        }
        let dependencies = match facts.consts.get(&name) {
            Some(ConstInit::Items(items)) => items
                .iter()
                .filter_map(|item| match item {
                    Item::Spread(target) => Some(target.clone()),
                    Item::Literal(_) => None,
                })
                .collect(),
            Some(ConstInit::Derived { dependencies, .. }) => dependencies.clone(),
            Some(ConstInit::Invalid) | None => Vec::new(),
        };
        for dependency in dependencies {
            facts.mutated.insert(dependency.clone());
            stack.push(dependency);
        }
    }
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

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "facts_tests.rs"]
mod tests;
