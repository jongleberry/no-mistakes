//! Follow a default namespace member only when an ambient declaration
//! explicitly aliases it to a member of a namespace import.
use super::{Module, Type};
use oxc_ast::ast::{
    Declaration, ExportDefaultDeclarationKind, ImportDeclarationSpecifier, Program, Statement,
    TSNamespaceDeclarationBody, TSType, TSTypeName,
};
use std::collections::BTreeMap;

impl Module {
    pub(super) fn qualified_imports(&mut self, program: &Program<'_>) {
        let mut namespaces = BTreeMap::new();
        let mut default = None;
        for statement in &program.body {
            match statement {
                Statement::ImportDeclaration(import) => {
                    for item in import.specifiers.iter().flatten() {
                        match item {
                            ImportDeclarationSpecifier::ImportDefaultSpecifier(spec) => {
                                self.defaults.insert(
                                    spec.local.name.to_string(),
                                    no_mistakes_ts_facts::ast::js_literal(&import.source)
                                        .to_string(),
                                );
                            }
                            ImportDeclarationSpecifier::ImportNamespaceSpecifier(spec) => {
                                namespaces.insert(
                                    spec.local.name.as_str(),
                                    no_mistakes_ts_facts::ast::js_literal(&import.source)
                                        .to_string(),
                                );
                            }
                            _ => {}
                        }
                    }
                }
                Statement::ExportDefaultDeclaration(export) => {
                    if let ExportDefaultDeclarationKind::Identifier(id) = &export.declaration {
                        default = Some(id.name.as_str());
                    }
                }
                _ => {}
            }
        }
        let Some(default) = default else { return };
        let mut declarations = program.body.iter().filter_map(|statement| {
            let Declaration::TSNamespaceDeclaration(ns) = statement.as_declaration()? else {
                return None;
            };
            (ns.id.name == default).then_some(ns)
        });
        let (Some(ns), None) = (declarations.next(), declarations.next()) else {
            return;
        };
        let TSNamespaceDeclarationBody::TSModuleBlock(block) = &ns.body else {
            return;
        };
        if !ns.declare {
            return;
        }
        // Avoid binding an import through a name declared inside the namespace.
        let mut aliases = BTreeMap::new();
        for item in &block.body {
            let Statement::TSTypeAliasDeclaration(alias) = item else {
                return;
            };
            let name = alias.id.name.as_str();
            if namespaces.contains_key(name) || aliases.insert(name, alias).is_some() {
                return;
            }
        }
        for alias in aliases.into_values() {
            let TSType::TSTypeReference(reference) = &alias.type_annotation else {
                continue;
            };
            let TSTypeName::QualifiedName(member) = &reference.type_name else {
                continue;
            };
            let TSTypeName::IdentifierReference(base) = &member.left else {
                continue;
            };
            if alias.type_parameters.is_some() || reference.type_arguments.is_some() {
                continue;
            }
            if let Some(source) = namespaces.get(base.name.as_str()) {
                self.default_members.insert(
                    alias.id.name.to_string(),
                    Type::Import(source.clone(), member.right.name.to_string()),
                );
            }
        }
    }
}

pub(super) fn prove_member(
    env: &super::prove::Env<'_>,
    base: &str,
    member: &str,
    path: &[String],
    file: &std::path::Path,
    module: &Module,
) -> Result<(), String> {
    let missing = "unresolved namespace member; import the executor type by name";
    let source = module.defaults.get(base).ok_or(missing)?;
    let (target, _) = (env.resolve)(source, member, file).ok_or(missing)?;
    let home = (env.lookup)(&target).ok_or(missing)?;
    let ty = home.default_members.get(member).ok_or(missing)?;
    super::prove::prove(env, ty, path, &target, &home)
}
