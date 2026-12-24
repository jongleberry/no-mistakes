use super::Lowerer;
use crate::navigation::ir::{Expr, ExprId, Key, UNKNOWN};
use no_mistakes_ts_facts::ast::{js_literal, module_export_name};
use oxc_ast::ast::{
    ExportDefaultDeclarationKind, ImportDeclaration, ImportDeclarationSpecifier, ModuleDeclaration,
    ModuleExportName, TSImportEqualsDeclaration, TSModuleReference, TSNamespaceDeclaration,
};
use oxc_ast_visit::{walk, Visit};

impl<'a> Lowerer<'_> {
    pub(super) fn module_declaration(&mut self, declaration: &ModuleDeclaration<'a>) {
        match declaration {
            ModuleDeclaration::ImportDeclaration(import) => self.import(import),
            ModuleDeclaration::ExportAllDeclaration(export) => {
                let specifier = self.text(&js_literal(&export.source));
                match &export.exported {
                    Some(name) => {
                        let value = self.push(Expr::Namespace(specifier));
                        self.export(&module_export_name(name), value);
                    }
                    None => self.file.star_exports.push(specifier),
                }
            }
            ModuleDeclaration::ExportDefaultDeclaration(export) => {
                let value = match &export.declaration {
                    ExportDefaultDeclarationKind::FunctionDeclaration(function) => {
                        let value = self.function(function).unwrap_or(UNKNOWN);
                        if let Some(id) = &function.id {
                            self.declare(self.context.scope, id.name.as_str(), Some(value));
                        }
                        value
                    }
                    ExportDefaultDeclarationKind::ClassDeclaration(class) => {
                        let value = self.class(class);
                        if let Some(id) = &class.id {
                            self.declare(self.context.scope, id.name.as_str(), Some(value));
                        }
                        value
                    }
                    ExportDefaultDeclarationKind::TSInterfaceDeclaration(_) => return,
                    expression => self.expression(expression.to_expression()),
                };
                self.export("default", value);
            }
            ModuleDeclaration::ExportDeclaration(export) => {
                self.declared.clear();
                self.visit_declaration(&export.declaration);
                for name in std::mem::take(&mut self.declared) {
                    let value = self.push(Expr::Unknown);
                    self.reads.push((value, self.context.scope, name));
                    self.file.exports.push((name, value));
                }
            }
            ModuleDeclaration::ExportNamedDeclaration(export) => {
                for specifier in &export.specifiers {
                    let value = match &specifier.local {
                        ModuleExportName::IdentifierName(name) => self.read(name.name.as_str()),
                        ModuleExportName::IdentifierReference(name) => {
                            self.read(name.name.as_str())
                        }
                        ModuleExportName::StringLiteral(_) => UNKNOWN,
                    };
                    self.export(&module_export_name(&specifier.exported), value);
                }
            }
            ModuleDeclaration::ExportFromDeclaration(export) => {
                for specifier in &export.specifiers {
                    let source = self.text(&js_literal(&export.source));
                    let name = self.text(&module_export_name(&specifier.local));
                    let value = self.push(Expr::Import(source, name));
                    self.export(&module_export_name(&specifier.exported), value);
                }
            }
            ModuleDeclaration::TSExportAssignment(export) => {
                self.file.commonjs = Some(self.expression(&export.expression));
            }
            ModuleDeclaration::TSNamespaceExportDeclaration(_) => {}
        }
    }

    fn export(&mut self, name: &str, value: ExprId) {
        let name = self.text(name);
        self.file.exports.push((name, value));
    }

    fn import(&mut self, import: &ImportDeclaration<'a>) {
        let source = self.text(&js_literal(&import.source));
        let Some(specifiers) = &import.specifiers else {
            self.file.side_effect_imports.push(source);
            return;
        };
        for specifier in specifiers {
            let (local, value) = match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(named) => {
                    let imported = self.text(&module_export_name(&named.imported));
                    (&named.local, Expr::Import(source, imported))
                }
                ImportDeclarationSpecifier::ImportDefaultSpecifier(default) => {
                    (&default.local, Expr::Import(source, self.text("default")))
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(namespace) => {
                    (&namespace.local, Expr::Namespace(source))
                }
            };
            let value = self.push(value);
            self.declare(0, local.name.as_str(), Some(value));
        }
    }

    /// `import pages = require('./pages')`, which reads `module.exports`.
    pub(super) fn import_equals(&mut self, import: &TSImportEqualsDeclaration<'a>) {
        let value = match &import.module_reference {
            TSModuleReference::ExternalModuleReference(module) => {
                let require = self.text("require");
                let callee = self.push(Expr::Global(require));
                let source = self.literal(&js_literal(&module.expression));
                let arguments = self.file.push_list([source]);
                self.push(Expr::Call(callee, arguments))
            }
            TSModuleReference::IdentifierReference(name) => self.read(name.name.as_str()),
            TSModuleReference::QualifiedName(_) => UNKNOWN,
        };
        self.declare(self.context.scope, import.id.name.as_str(), Some(value));
    }

    /// A namespace is an object that holds its exports.
    pub(super) fn namespace(&mut self, namespace: &TSNamespaceDeclaration<'a>) -> ExprId {
        let outer = std::mem::take(&mut self.file.exports);
        self.in_scope(|lowerer| {
            lowerer.context.var_scope = lowerer.context.scope;
            lowerer.context.export_scope = lowerer.context.scope;
            walk::walk_ts_namespace_declaration(lowerer, namespace);
        });
        let members = std::mem::replace(&mut self.file.exports, outer);
        let members = members
            .into_iter()
            .map(|(name, value)| (Key::Named(name), value));
        let members = self.file.push_properties(members);
        self.push(Expr::Object(members))
    }

    /// Find `module.exports = value`, `module.exports.name = value` and
    /// `exports.name = value` once names are resolved.
    pub(super) fn collect_commonjs_exports(&mut self) {
        for (object, name, value) in std::mem::take(&mut self.member_writes) {
            if self.is_global(object, "module") && self.file.text(name) == "exports" {
                self.file.commonjs = Some(value);
            } else if self.is_global(object, "exports") || self.is_module_exports(object) {
                self.file.exports.push((name, value));
            }
        }
    }

    fn is_global(&self, id: ExprId, name: &str) -> bool {
        matches!(self.file.expressions[id as usize], Expr::Global(global) if self.file.text(global) == name)
    }

    fn is_module_exports(&self, id: ExprId) -> bool {
        matches!(
            self.file.expressions[id as usize],
            Expr::Member(object, name)
                if self.file.text(name) == "exports" && self.is_global(object, "module")
        )
    }
}
