//! What one exporting module says an exported name's members are.
use super::super::derived::{Ctx, Vals};
use super::super::export_trust::literal_as_const;
use super::super::filtered::{self, strings};
use super::super::{BindingPattern, Declaration, Program, Statement};
use super::ImportKind;
use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_ts_facts::ast::{js_literal, module_export_name};
use no_mistakes_ts_facts::derived_arrays::{array_values, Val};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Expression, ImportDeclarationSpecifier, TSType, TSTypeAliasDeclaration, TSTypeQueryExprName,
    VariableDeclarator,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportedLiterals {
    Values(Vec<String>),
    /// Another module declares it.
    Follow {
        specifier: String,
        name: String,
    },
}

#[derive(Default)]
struct Module<'p, 'a> {
    aliases: FxHashMap<&'p str, &'p TSTypeAliasDeclaration<'a>>,
    consts: FxHashMap<&'p str, &'p VariableDeclarator<'a>>,
    imports: FxHashMap<&'p str, (String, String)>,
    /// Exported name to local name.
    exports: FxHashMap<String, String>,
    forwards: FxHashMap<String, (String, String)>,
}

impl<'p, 'a> Module<'p, 'a> {
    fn declare(&mut self, declaration: &'p Declaration<'a>, exported: bool) {
        let names: Vec<&'p str> = match declaration {
            Declaration::TSTypeAliasDeclaration(alias) => {
                self.aliases.insert(alias.id.name.as_str(), alias);
                vec![alias.id.name.as_str()]
            }
            Declaration::VariableDeclaration(declaration) if declaration.kind.is_const() => {
                declaration
                    .declarations
                    .iter()
                    .filter_map(|item| {
                        let BindingPattern::BindingIdentifier(name) = &item.id else {
                            return None;
                        };
                        self.consts.insert(name.name.as_str(), item);
                        Some(name.name.as_str())
                    })
                    .collect()
            }
            _ => return,
        };
        if exported {
            for name in names {
                self.exports.insert(name.to_owned(), name.to_owned());
            }
        }
    }

    fn read(program: &'p Program<'a>) -> Self {
        let mut module = Self::default();
        for statement in &program.body {
            match statement {
                Statement::ExportDeclaration(export) => module.declare(&export.declaration, true),
                Statement::ImportDeclaration(import) => {
                    for binding in import.specifiers.iter().flatten() {
                        if let ImportDeclarationSpecifier::ImportSpecifier(named) = binding {
                            module.imports.insert(
                                named.local.name.as_str(),
                                (
                                    js_literal(&import.source).into_owned(),
                                    module_export_name(&named.imported).into_owned(),
                                ),
                            );
                        }
                    }
                }
                Statement::ExportNamedDeclaration(export) => {
                    for specifier in &export.specifiers {
                        module.exports.insert(
                            module_export_name(&specifier.exported).into_owned(),
                            module_export_name(&specifier.local).into_owned(),
                        );
                    }
                }
                Statement::ExportFromDeclaration(export) => {
                    for specifier in &export.specifiers {
                        module.forwards.insert(
                            module_export_name(&specifier.exported).into_owned(),
                            (
                                js_literal(&export.source).into_owned(),
                                module_export_name(&specifier.local).into_owned(),
                            ),
                        );
                    }
                }
                _ => {
                    if let Some(declaration) = statement.as_declaration() {
                        module.declare(declaration, false);
                    }
                }
            }
        }
        module
    }

    /// The strings of a top-level `[..] as const`, or of a filter over one.
    fn list(&self, program: &Program<'_>, source: &str, name: &str) -> Option<Vec<String>> {
        if let Some(item) = self.consts.get(name) {
            if literal_as_const(item) {
                let Expression::ArrayExpression(array) = unwrap_ts_wrappers(item.init.as_ref()?)
                else {
                    return None;
                };
                let none = Vals::default();
                return strings(&array_values(array, &Ctx::new(&none, source)).ok()?);
            }
        }
        let mut closed = Vals::default();
        for (name, item) in &self.consts {
            if literal_as_const(item) {
                if let Some(values) = self.list(program, source, name) {
                    let values = values.into_iter().map(Val::Str).collect();
                    closed.insert((*name).to_owned(), values);
                }
            }
        }
        filtered::values(program, &closed, &FxHashSet::default(), source)
            .into_iter()
            .find(|(known, _)| known == name)
            .map(|(_, values)| values)
    }

    fn alias(&self, program: &Program<'_>, source: &str, ty: &TSType<'_>) -> Option<Vec<String>> {
        if let Some(values) = crate::embedded::walk::closed_values::types::inline_strings(ty) {
            return Some(values);
        }
        let TSType::TSIndexedAccessType(indexed) = ty else {
            return None;
        };
        if !matches!(indexed.index_type, TSType::TSNumberKeyword(_)) {
            return None;
        }
        let mut object = &indexed.object_type;
        while let TSType::TSParenthesizedType(inner) = object {
            object = &inner.type_annotation;
        }
        let TSType::TSTypeQuery(query) = object else {
            return None;
        };
        let TSTypeQueryExprName::IdentifierReference(name) = &query.expr_name else {
            return None;
        };
        self.list(program, source, name.name.as_str())
    }
}

/// The members of `name` as exported by `program`, for one kind of use.
pub fn exported_literals(
    program: &Program<'_>,
    source: &str,
    name: &str,
    kind: ImportKind,
) -> Option<ExportedLiterals> {
    let module = Module::read(program);
    // A type and a value may share a name with different members.
    if module.forwards.contains_key(name) && module.exports.contains_key(name) {
        return None;
    }
    if let Some((specifier, name)) = module.forwards.get(name).cloned() {
        return Some(ExportedLiterals::Follow { specifier, name });
    }
    let local = module.exports.get(name)?;
    if let Some((specifier, name)) = module.imports.get(local.as_str()).cloned() {
        return Some(ExportedLiterals::Follow { specifier, name });
    }
    let values = match kind {
        ImportKind::Type => {
            let alias = module.aliases.get(local.as_str())?;
            if alias.type_parameters.is_some() {
                return None;
            }
            module.alias(program, source, &alias.type_annotation)?
        }
        // Only a declared tuple: a runtime filter here is not a type fact.
        ImportKind::Query | ImportKind::Filter => {
            if !literal_as_const(module.consts.get(local.as_str())?) {
                return None;
            }
            module.list(program, source, local)?
        }
    };
    (!values.is_empty()).then_some(ExportedLiterals::Values(values))
}
