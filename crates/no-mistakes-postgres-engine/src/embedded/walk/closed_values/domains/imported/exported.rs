//! What one exporting module says an exported name's members are.
mod all;
mod declared;
mod derived_rows;
mod kinds;
use super::super::derived::{Ctx, Vals};
use super::super::export_trust::literal_as_const;
use super::super::filtered::strings;
use super::super::Domains;
use super::super::{BindingPattern, Declaration, Program, Statement};
use super::ImportKind;
use crate::fx::FxHashMap;
pub use all::ModuleLiterals;
pub(in crate::embedded::walk::closed_values::domains) use declared::truthiness_key;
use no_mistakes_ts_facts::ast::{js_literal, module_export_name};
use no_mistakes_ts_facts::derived_arrays::array_values;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Expression, ImportDeclarationSpecifier, TSTypeAliasDeclaration, VariableDeclarator,
};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ExportedLiterals {
    Values(Vec<String>),
    Lookup(BTreeMap<String, String>),
    Rows(Vec<BTreeMap<String, String>>),
    Follow { specifier: String, name: String },
}

#[derive(Default)]
struct Module<'p, 'a> {
    aliases: FxHashMap<&'p str, &'p TSTypeAliasDeclaration<'a>>,
    consts: FxHashMap<&'p str, &'p VariableDeclarator<'a>>,
    const_strings: FxHashMap<String, String>,
    imports: FxHashMap<&'p str, (String, String)>,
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
                        super::super::arrays::consts::maybe_record_const_string(
                            item,
                            &mut self.const_strings,
                        );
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

    /// The strings of a top-level `[..] as const`.
    fn list(&self, source: &str, name: &str) -> Option<Vec<String>> {
        let item = self.consts.get(name)?;
        if !literal_as_const(item) {
            return None;
        }
        let Expression::ArrayExpression(array) = unwrap_ts_wrappers(item.init.as_ref()?) else {
            return None;
        };
        let none = Vals::default();
        strings(&array_values(array, &Ctx::new(&none, source)).ok()?)
    }
}

/// The members of `name` as exported by `program`, for one kind of use.
fn literals(
    module: &Module<'_, '_>,
    source: &str,
    name: &str,
    kind: ImportKind,
    closed: Option<&Domains>,
) -> Option<ExportedLiterals> {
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
            module.alias(source, &alias.type_annotation)?
        }
        // Only a declared tuple: a runtime filter here is not a type fact.
        ImportKind::Query | ImportKind::Filter => {
            kinds::query_or_filter(module, source, name, local, kind)?
        }
        ImportKind::Const => {
            let value = module.const_strings.get(local.as_str())?.clone();
            return Some(ExportedLiterals::Values(vec![value]));
        }
        ImportKind::Find => {
            return kinds::find(module, source, name, local)
                .or_else(|| derived_rows::rows(closed?, name, local))
        }
        ImportKind::Catalog => return kinds::catalog(module, name, local),
        ImportKind::Record => return kinds::record(module, name, local),
        ImportKind::Lookup | ImportKind::Key => return None,
    };
    (!values.is_empty()).then_some(ExportedLiterals::Values(values))
}
