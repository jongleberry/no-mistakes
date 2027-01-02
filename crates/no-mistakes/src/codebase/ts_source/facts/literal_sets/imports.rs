use oxc_ast::ast::{
    Declaration, ExportDefaultDeclarationKind, ImportDeclarationSpecifier, Program, Statement,
    TSSignature, TSType, TSTypeName,
};
use std::collections::{BTreeMap, BTreeSet};

pub(super) type Imports = BTreeMap<String, (String, String)>;

pub(super) fn named(program: &Program<'_>) -> Imports {
    let mut imports = Imports::new();
    let mut seen = BTreeSet::new();
    for statement in &program.body {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        for spec in import.specifiers.iter().flatten() {
            let local = spec.local().name.as_str();
            if !seen.insert(local) {
                imports.remove(local);
                continue;
            }
            let ImportDeclarationSpecifier::ImportSpecifier(spec) = spec else {
                continue;
            };
            let Some(path) = import.source.value.as_str() else {
                continue;
            };
            if (path.starts_with("./") || path.starts_with("../"))
                && [".mts", ".ts", ".cts", ".tsx"]
                    .iter()
                    .any(|ext| path.ends_with(ext))
            {
                imports.insert(
                    local.to_owned(),
                    (path.to_owned(), spec.imported.name().to_string()),
                );
            }
        }
    }
    imports
}

/// Only direct exports with a complete, closed list of keys can prove absence.
/// A second declaration (including a merged interface) invalidates that list.
pub type Shapes = BTreeMap<String, BTreeSet<String>>;

pub(crate) fn shapes(program: &Program<'_>) -> Shapes {
    let mut declarations = BTreeMap::new();
    let mut exports = BTreeSet::new();
    let mut ambiguous = BTreeSet::new();
    for statement in &program.body {
        let (decl, exported) = match statement {
            Statement::ExportDeclaration(export) => (Some(&export.declaration), true),
            Statement::ExportNamedDeclaration(export) => {
                for spec in &export.specifiers {
                    ambiguous.insert(spec.exported.name().to_string());
                }
                continue;
            }
            Statement::ExportDefaultDeclaration(export) => {
                match &export.declaration {
                    ExportDefaultDeclarationKind::TSInterfaceDeclaration(item) => {
                        declarations.insert(item.id.name.as_str(), None);
                    }
                    ExportDefaultDeclarationKind::ClassDeclaration(class) => {
                        if let Some(id) = &class.id {
                            declarations.insert(id.name.as_str(), None);
                        }
                    }
                    _ => {}
                }
                continue;
            }
            Statement::ImportDeclaration(import) => {
                for spec in import.specifiers.iter().flatten() {
                    declarations.insert(spec.local().name.as_str(), None);
                }
                continue;
            }
            other => (other.as_declaration(), false),
        };
        let (name, shape) = match decl {
            Some(Declaration::TSInterfaceDeclaration(item)) => {
                let fields = (item.type_parameters.is_none() && item.extends.is_empty())
                    .then_some(Shape::Fields(&item.body.body));
                (item.id.name.as_str(), fields)
            }
            Some(Declaration::TSTypeAliasDeclaration(item)) => (item.id.name.as_str(), alias(item)),
            Some(Declaration::ClassDeclaration(class)) => {
                let Some(id) = &class.id else { continue };
                (id.name.as_str(), None)
            }
            Some(Declaration::TSEnumDeclaration(item)) => (item.id.name.as_str(), None),
            _ => continue,
        };
        if declarations.insert(name, shape).is_some() {
            declarations.insert(name, None);
        }
        if exported {
            exports.insert(name);
        }
    }
    exports
        .into_iter()
        .filter_map(|name| {
            if ambiguous.contains(name) {
                return None;
            }
            let mut current = name;
            for _ in 0..declarations.len() {
                match declarations.get(current)?.as_ref()? {
                    Shape::Alias(next) => current = next,
                    Shape::Fields(fields) => return Some((name.to_owned(), keys(fields)?)),
                }
            }
            None
        })
        .collect()
}

enum Shape<'a> {
    Alias(&'a str),
    Fields(&'a [TSSignature<'a>]),
}

fn keys(fields: &[TSSignature<'_>]) -> Option<BTreeSet<String>> {
    fields
        .iter()
        .map(|field| {
            let key = match field {
                TSSignature::TSPropertySignature(field) => &field.key,
                TSSignature::TSMethodSignature(method) => &method.key,
                _ => return None,
            };
            if key.is_computed() {
                return None;
            }
            Some(key.static_name()?.as_str()?.to_owned())
        })
        .collect()
}

fn alias<'a>(item: &'a oxc_ast::ast::TSTypeAliasDeclaration<'a>) -> Option<Shape<'a>> {
    if item.type_parameters.is_some() {
        None
    } else {
        match item.type_annotation.without_parenthesized() {
            TSType::TSTypeLiteral(obj) => Some(Shape::Fields(&obj.members)),
            TSType::TSTypeReference(reference) if reference.type_arguments.is_none() => {
                match &reference.type_name {
                    TSTypeName::IdentifierReference(id) => Some(Shape::Alias(id.name.as_str())),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}
