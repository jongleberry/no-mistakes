use super::members::{template_text, text, Member};
use super::{returned::Helpers, LiteralSet, Target};
use no_mistakes_rule_kernel::finite_set::ImportedField;
use oxc_ast::ast::{
    BindingPattern, Declaration, ExportDefaultDeclarationKind, Expression, Program, Statement,
    TSType, TSTypeName,
};
use std::collections::{btree_map::Entry, BTreeMap};

mod types;
pub(super) use types::from_type;

/// Module-level `const` bindings and non-generic type aliases in one file.
/// `None` marks an imported, mutable, generic or duplicate binding.
#[derive(Default)]
pub(super) struct ModuleBindings<'a> {
    module: bool,
    imports: super::imports::Imports,
    annotated: std::collections::BTreeSet<&'a str>,
    consts: BTreeMap<&'a str, Option<&'a Expression<'a>>>,
    pub(super) aliases: BTreeMap<&'a str, Option<&'a TSType<'a>>>,
}

impl<'a> ModuleBindings<'a> {
    pub(super) fn in_module(program: &'a Program<'a>) -> Self {
        let mut bindings = Self {
            module: true,
            imports: super::imports::named(program),
            ..Self::default()
        };
        for statement in &program.body {
            let declaration = match statement {
                Statement::ImportDeclaration(import) => {
                    for specifier in import.specifiers.iter().flatten() {
                        let name = specifier.local().name.as_str();
                        if matches!(name, "Extract" | "Exclude" | "Array" | "ReadonlyArray") {
                            bindings.aliases.insert(name, None);
                        }
                        // Only this name would otherwise look like a known non-string.
                        if !import.import_kind.is_type() && name == "undefined" {
                            insert_unique(&mut bindings.consts, "undefined", None);
                        }
                    }
                    continue;
                }
                Statement::ExportDefaultDeclaration(export) => {
                    let id = match &export.declaration {
                        ExportDefaultDeclarationKind::ClassDeclaration(class) => class.id.as_ref(),
                        ExportDefaultDeclarationKind::TSInterfaceDeclaration(interface) => {
                            Some(&interface.id)
                        }
                        _ => None,
                    };
                    if let Some(id) = id {
                        bindings.aliases.insert(id.name.as_str(), None);
                    }
                    continue;
                }
                Statement::ExportDeclaration(export) => Some(&export.declaration),
                other => other.as_declaration(),
            };
            match declaration {
                Some(Declaration::VariableDeclaration(vars)) => {
                    let is_const = vars.kind.is_const();
                    for var in &vars.declarations {
                        if let BindingPattern::BindingIdentifier(id) = &var.id {
                            if var.type_annotation.is_some() {
                                bindings.annotated.insert(id.name.as_str());
                            }
                            let init = if is_const { var.init.as_ref() } else { None };
                            insert_unique(&mut bindings.consts, id.name.as_str(), init);
                        }
                    }
                }
                Some(Declaration::TSTypeAliasDeclaration(alias)) => {
                    let ty = if alias.type_parameters.is_none() {
                        Some(&alias.type_annotation)
                    } else {
                        None
                    };
                    insert_unique(&mut bindings.aliases, alias.id.name.as_str(), ty);
                }
                Some(Declaration::TSInterfaceDeclaration(interface)) => {
                    bindings.aliases.insert(interface.id.name.as_str(), None);
                }
                Some(Declaration::TSEnumDeclaration(enumeration)) => {
                    bindings.aliases.insert(enumeration.id.name.as_str(), None);
                }
                Some(Declaration::ClassDeclaration(class)) => {
                    if let Some(id) = &class.id {
                        bindings.aliases.insert(id.name.as_str(), None);
                    }
                }
                Some(Declaration::TSImportEqualsDeclaration(import)) => {
                    bindings.aliases.insert(import.id.name.as_str(), None);
                }
                _ => {}
            }
        }
        bindings
    }

    pub(super) fn imported_member(
        &self,
        item: &TSType<'_>,
        name: &str,
    ) -> Result<Option<ImportedField>, &'static str> {
        let TSType::TSTypeReference(reference) = item.without_parenthesized() else {
            return Ok(None);
        };
        let TSTypeName::IdentifierReference(id) = &reference.type_name else {
            return Ok(None);
        };
        let local = id.name.as_str();
        let Some((module, exported)) = self.imports.get(local) else {
            return Ok(None);
        };
        if reference.type_arguments.is_some() || self.aliases.contains_key(local) {
            return Err("generic or ambiguous imported intersection member");
        }
        Ok(Some(ImportedField {
            module: module.into(),
            exported: exported.clone(),
            property: name.to_owned(),
        }))
    }

    pub(super) fn resolve_string(&self, name: &str, helpers: &Helpers) -> Member {
        if name == "undefined" && !self.consts.contains_key(name) {
            return Member::NotText;
        }
        let mut visiting = std::collections::BTreeSet::new();
        let mut current = name;
        while let Some((key, Some(expr))) = self.consts.get_key_value(current) {
            if !visiting.insert(key) {
                break;
            }
            match helpers.unwrap(expr) {
                Expression::StringLiteral(value) => return text(value.value.as_str()),
                Expression::TemplateLiteral(template) => return template_text(template),
                Expression::Identifier(next) => current = next.name.as_str(),
                _ => break,
            }
        }
        Member::Unknown
    }
}

fn insert_unique<'a, T>(map: &mut BTreeMap<&'a str, Option<T>>, name: &'a str, value: Option<T>) {
    match map.entry(name) {
        Entry::Vacant(entry) => {
            entry.insert(value);
        }
        Entry::Occupied(mut entry) => {
            entry.insert(None);
        }
    }
}
