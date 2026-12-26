//! Import, `var`, and lexical binding predeclaration for `value_uses`.

use super::value_uses::{BindingKind, ASSERT_MODULES};
use super::value_uses_scan::Scan;
use oxc_ast::ast::{
    ArrowFunctionExpression, Class, Declaration, ExportDefaultDeclarationKind, Function,
    ImportDeclarationSpecifier, Statement, StaticBlock, TSModuleBlock, VariableDeclaration,
    VariableDeclarationKind,
};
use oxc_ast_visit::Visit;
use oxc_syntax::scope::ScopeFlags;

struct HoistVar<'s, 'r>(&'s mut Scan<'r>);

impl<'a> Visit<'a> for HoistVar<'_, '_> {
    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}
    fn visit_arrow_function_expression(&mut self, _: &ArrowFunctionExpression<'a>) {}
    fn visit_class(&mut self, _: &Class<'a>) {}
    fn visit_static_block(&mut self, _: &StaticBlock<'a>) {}
    fn visit_ts_module_block(&mut self, _: &TSModuleBlock<'a>) {}

    fn visit_variable_declaration(&mut self, decl: &VariableDeclaration<'a>) {
        if decl.kind == VariableDeclarationKind::Var {
            for declarator in &decl.declarations {
                self.0.shadow_pattern(&declarator.id);
            }
        }
    }
}

impl Scan<'_> {
    pub(super) fn predeclare_imports(&mut self, statements: &[Statement<'_>]) {
        for statement in statements {
            match statement {
                Statement::ImportDeclaration(decl) if !decl.import_kind.is_type() => {
                    let module = no_mistakes_ts_facts::ast::js_literal(&decl.source);
                    let is_assert = ASSERT_MODULES.contains(&module.as_ref());
                    for specifier in decl.specifiers.iter().flatten() {
                        if matches!(
                            specifier,
                            ImportDeclarationSpecifier::ImportSpecifier(named)
                                if named.import_kind.is_type()
                        ) {
                            continue;
                        }
                        let local = specifier.local().name.as_str();
                        let asserts = is_assert
                            && !self.reassigned.contains(local)
                            && match specifier {
                                ImportDeclarationSpecifier::ImportSpecifier(named) => {
                                    matches!(named.imported.name().as_ref(), "ok" | "strict")
                                }
                                _ => true,
                            };
                        let kind = if asserts {
                            BindingKind::Assert
                        } else {
                            BindingKind::Shadowed
                        };
                        self.bind(local.to_owned(), kind);
                    }
                }
                Statement::TSImportEqualsDeclaration(decl) if !decl.import_kind.is_type() => {
                    self.bind(decl.id.name.to_string(), BindingKind::Shadowed);
                }
                Statement::ExportDeclaration(export) => {
                    if let Declaration::TSImportEqualsDeclaration(decl) = &export.declaration {
                        if !decl.import_kind.is_type() {
                            self.bind(decl.id.name.to_string(), BindingKind::Shadowed);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    pub(super) fn predeclare_var_scope(&mut self, statements: &[Statement<'_>]) {
        let mut hoist = HoistVar(self);
        for statement in statements {
            hoist.visit_statement(statement);
        }
        self.predeclare_lexical(statements);
    }

    pub(super) fn predeclare_lexical(&mut self, statements: &[Statement<'_>]) {
        for statement in statements {
            match statement {
                Statement::ExportDeclaration(export) => {
                    self.predeclare_declaration(&export.declaration);
                }
                Statement::ExportDefaultDeclaration(export) => {
                    let id = match &export.declaration {
                        ExportDefaultDeclarationKind::FunctionDeclaration(func) => func.id.as_ref(),
                        ExportDefaultDeclarationKind::ClassDeclaration(class) => class.id.as_ref(),
                        _ => None,
                    };
                    if let Some(id) = id {
                        self.bind(id.name.to_string(), BindingKind::Shadowed);
                    }
                }
                _ => {
                    if let Some(decl) = statement.as_declaration() {
                        self.predeclare_declaration(decl);
                    }
                }
            }
        }
    }

    fn predeclare_declaration(&mut self, decl: &Declaration<'_>) {
        match decl {
            Declaration::VariableDeclaration(var_decl)
                if var_decl.kind != VariableDeclarationKind::Var =>
            {
                for declarator in &var_decl.declarations {
                    self.shadow_pattern(&declarator.id);
                }
            }
            Declaration::FunctionDeclaration(func) => {
                if let Some(id) = &func.id {
                    self.bind(id.name.to_string(), BindingKind::Shadowed);
                }
            }
            Declaration::ClassDeclaration(class) => {
                if let Some(id) = &class.id {
                    self.bind(id.name.to_string(), BindingKind::Shadowed);
                }
            }
            Declaration::TSEnumDeclaration(enum_decl) => {
                self.bind(enum_decl.id.name.to_string(), BindingKind::Shadowed);
            }
            Declaration::TSNamespaceDeclaration(ns_decl) => {
                self.bind(ns_decl.id.name.to_string(), BindingKind::Shadowed);
            }
            Declaration::TSImportEqualsDeclaration(import_eq)
                if !import_eq.import_kind.is_type() =>
            {
                self.bind(import_eq.id.name.to_string(), BindingKind::Shadowed);
            }
            _ => {}
        }
    }
}
