use super::mutation::mutated_names;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrayExpressionElement, BindingPattern, Declaration, Expression, ImportDeclarationSpecifier,
    Program, Statement, VariableDeclaration, VariableDeclarationKind,
};
use std::collections::{HashMap, HashSet};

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
    /// `const` bindings; `None` when the initializer is not a static array.
    pub consts: HashMap<String, Option<Vec<Item>>>,
    /// `let` and `var` bindings, which are never static.
    pub mutable: HashSet<String>,
    pub mutated: HashSet<String>,
    /// Local name to (specifier, imported name).
    pub imports: HashMap<String, (String, String)>,
    pub exports: HashMap<String, Export>,
}

pub(super) fn extract(program: &Program<'_>) -> Facts {
    let mut facts = Facts {
        mutated: mutated_names(program),
        ..Facts::default()
    };
    for statement in &program.body {
        match statement {
            Statement::VariableDeclaration(decl) => note_declaration(decl, &mut facts, false),
            Statement::ImportDeclaration(import) if !import.import_kind.is_type() => {
                let source = crate::ast::js_literal(&import.source).into_owned();
                for specifier in import.specifiers.iter().flatten() {
                    if let ImportDeclarationSpecifier::ImportSpecifier(s) = specifier {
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
            Statement::ExportDeclaration(export) => {
                if let Declaration::VariableDeclaration(decl) = &export.declaration {
                    note_declaration(decl, &mut facts, true);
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
    facts
}

fn note_declaration(decl: &VariableDeclaration<'_>, facts: &mut Facts, exported: bool) {
    for declarator in &decl.declarations {
        let BindingPattern::BindingIdentifier(id) = &declarator.id else {
            continue;
        };
        let name = id.name.to_string();
        if decl.kind != VariableDeclarationKind::Const {
            facts.mutable.insert(name.clone());
        } else if let Some(init) = &declarator.init {
            facts.consts.insert(name.clone(), items(init));
        }
        if exported && decl.kind == VariableDeclarationKind::Const {
            facts.exports.insert(name.clone(), Export::Local(name));
        }
    }
}

fn items(expr: &Expression<'_>) -> Option<Vec<Item>> {
    let Expression::ArrayExpression(array) = unwrap_ts_wrappers(expr) else {
        return None;
    };
    array
        .elements
        .iter()
        .map(|element| match element {
            ArrayExpressionElement::SpreadElement(spread) => {
                match unwrap_ts_wrappers(&spread.argument) {
                    Expression::Identifier(id) => Some(Item::Spread(id.name.to_string())),
                    _ => None,
                }
            }
            other => match other.as_expression().map(unwrap_ts_wrappers) {
                Some(Expression::StringLiteral(lit)) => {
                    Some(Item::Literal(crate::ast::js_literal(lit).into_owned()))
                }
                _ => None,
            },
        })
        .collect()
}
