use crate::integration_tests::test_config::shared;
use oxc_ast::ast::{
    ArrowFunctionExpression, Class, Declaration, ExportDefaultDeclarationKind, Function,
    ImportDeclarationSpecifier, Program, Statement, StaticBlock, TSExternalModuleDeclaration,
    TSGlobalDeclaration, TSNamespaceDeclaration, VariableDeclaration, VariableDeclarationKind,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;
use std::collections::BTreeSet;

/// Names whose top-level declarations TypeScript erases completely. A value-
/// looking `export { Name }` for one of these names is erased too, so it does
/// not shadow a runtime `export *` with the same public name.
pub(in crate::integration_tests::test_config) fn type_only_local_names(
    program: &Program<'_>,
) -> BTreeSet<String> {
    let mut type_only = BTreeSet::new();
    let mut runtime = BTreeSet::new();
    for statement in &program.body {
        let declaration = match statement {
            Statement::ExportDeclaration(export) => Some(&export.declaration),
            other => other.as_declaration(),
        };
        if let Some(declaration) = declaration {
            declaration_names(declaration, &mut type_only, &mut runtime);
        }
        if let Statement::ImportDeclaration(import) = statement {
            import_names(import, &mut type_only, &mut runtime);
        }
        if let Statement::ExportDefaultDeclaration(export) = statement {
            match &export.declaration {
                ExportDefaultDeclarationKind::FunctionDeclaration(function) => {
                    if let Some(id) = &function.id {
                        runtime.insert(id.name.to_string());
                    }
                }
                ExportDefaultDeclarationKind::ClassDeclaration(class) => {
                    if let Some(id) = &class.id {
                        runtime.insert(id.name.to_string());
                    }
                }
                ExportDefaultDeclarationKind::TSInterfaceDeclaration(interface) => {
                    type_only.insert(interface.id.name.to_string());
                }
                _ => {}
            }
        }
    }
    collect_hoisted_var_names(program, &mut runtime);
    type_only
        .into_iter()
        .filter(|name| !runtime.contains(name))
        .collect()
}

fn collect_hoisted_var_names(program: &Program<'_>, runtime: &mut BTreeSet<String>) {
    HoistedVarNames { runtime }.visit_program(program);
}

struct HoistedVarNames<'a> {
    runtime: &'a mut BTreeSet<String>,
}

impl<'a> Visit<'a> for HoistedVarNames<'_> {
    fn visit_variable_declaration(&mut self, declaration: &VariableDeclaration<'a>) {
        if declaration.kind == VariableDeclarationKind::Var {
            for declarator in &declaration.declarations {
                self.runtime
                    .extend(shared::binding_pattern_names(&declarator.id));
            }
        }
        walk::walk_variable_declaration(self, declaration);
    }

    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}

    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}

    fn visit_class(&mut self, _: &Class<'a>) {}

    fn visit_static_block(&mut self, _: &StaticBlock<'a>) {}

    fn visit_ts_namespace_declaration(&mut self, _: &TSNamespaceDeclaration<'a>) {}

    fn visit_ts_external_module_declaration(&mut self, _: &TSExternalModuleDeclaration<'a>) {}

    fn visit_ts_global_declaration(&mut self, _: &TSGlobalDeclaration<'a>) {}
}

fn declaration_names(
    declaration: &Declaration<'_>,
    type_only: &mut BTreeSet<String>,
    runtime: &mut BTreeSet<String>,
) {
    match declaration {
        Declaration::TSTypeAliasDeclaration(alias) => {
            type_only.insert(alias.id.name.to_string());
        }
        Declaration::TSInterfaceDeclaration(interface) => {
            type_only.insert(interface.id.name.to_string());
        }
        Declaration::VariableDeclaration(variable) => {
            for declarator in &variable.declarations {
                runtime.extend(shared::binding_pattern_names(&declarator.id));
            }
        }
        Declaration::FunctionDeclaration(function) => {
            if let Some(id) = &function.id {
                runtime.insert(id.name.to_string());
            }
        }
        Declaration::ClassDeclaration(class) => {
            if let Some(id) = &class.id {
                runtime.insert(id.name.to_string());
            }
        }
        Declaration::TSEnumDeclaration(enum_declaration) => {
            runtime.insert(enum_declaration.id.name.to_string());
        }
        Declaration::TSNamespaceDeclaration(namespace) => {
            runtime.insert(namespace.id.name.to_string());
        }
        Declaration::TSImportEqualsDeclaration(import) => {
            if import.import_kind.is_type() {
                type_only.insert(import.id.name.to_string());
            } else {
                runtime.insert(import.id.name.to_string());
            }
        }
        Declaration::TSExternalModuleDeclaration(_) | Declaration::TSGlobalDeclaration(_) => {}
    }
}

fn import_names(
    import: &oxc_ast::ast::ImportDeclaration<'_>,
    type_only: &mut BTreeSet<String>,
    runtime: &mut BTreeSet<String>,
) {
    let Some(specifiers) = &import.specifiers else {
        return;
    };
    for specifier in specifiers {
        let (local, type_specifier) = match specifier {
            ImportDeclarationSpecifier::ImportSpecifier(specifier) => {
                (&specifier.local, specifier.import_kind.is_type())
            }
            ImportDeclarationSpecifier::ImportDefaultSpecifier(specifier) => {
                (&specifier.local, false)
            }
            ImportDeclarationSpecifier::ImportNamespaceSpecifier(specifier) => {
                (&specifier.local, false)
            }
        };
        if import.import_kind.is_type() || type_specifier {
            type_only.insert(local.name.to_string());
        } else {
            runtime.insert(local.name.to_string());
        }
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
