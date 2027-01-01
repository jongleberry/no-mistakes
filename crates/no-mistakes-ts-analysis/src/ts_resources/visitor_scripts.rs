use super::bindings::Binding;
use super::bindings_require::{require_member_binding, require_module_or_promises};
use super::paths::is_import_meta_url;
use super::ResourceVisitor;
use oxc_ast::ast::{
    Argument, BindingPattern, Declaration, Expression, Statement, VariableDeclarationKind,
    VariableDeclarator,
};

impl ResourceVisitor<'_> {
    // A closure may run after later constants initialize. Resolve paths in the
    // declaring scope so a parameter in the closure cannot change their base.
    pub(super) fn predeclare_scripts(&mut self, statements: &[Statement<'_>]) {
        let constants = statements
            .iter()
            .filter_map(|statement| {
                let declaration = match statement {
                    Statement::VariableDeclaration(declaration) => declaration,
                    Statement::ExportDeclaration(export) => {
                        let Declaration::VariableDeclaration(declaration) = &export.declaration
                        else {
                            return None;
                        };
                        declaration
                    }
                    _ => return None,
                };
                (declaration.kind == VariableDeclarationKind::Const)
                    .then_some(&declaration.declarations)
            })
            .flatten();
        for declarator in constants.clone() {
            let Some(init) = &declarator.init else {
                continue;
            };
            let module = require_module_or_promises(init);
            if let Some(name) = &module {
                self.note_file_module(name);
            }
            let member = require_member_binding(init);
            self.has_fs_import |= matches!(member, Some(Binding::FsMethod(_)));
            if matches!(
                module.as_deref(),
                Some("node:path" | "path" | "node:child_process" | "child_process")
            ) || matches!(member, Some(Binding::DirectoryPath | Binding::SyncLaunch))
            {
                self.register_require(declarator);
            }
        }
        for declarator in constants.clone() {
            self.bind_module_directory(declarator);
        }
        for declarator in constants {
            self.bind_script_path(declarator);
            self.bind_file_base(declarator);
        }
    }

    pub(super) fn bind_module_directory(&mut self, declaration: &VariableDeclarator<'_>) {
        if !matches!(&declaration.id, BindingPattern::BindingIdentifier(id) if id.name == "__dirname")
        {
            return;
        }
        let Some(init) = &declaration.init else {
            return;
        };
        let is_directory = match init {
            Expression::StaticMemberExpression(member) => {
                member.property.name == "dirname"
                    && matches!(member.object, Expression::ImportMeta(_))
            }
            Expression::CallExpression(call) => {
                self.node_binding(&call.callee) == Some(Binding::Dirname)
                    && matches!(call.arguments.as_slice(), [Argument::CallExpression(inner)]
                        if self.node_binding(&inner.callee) == Some(Binding::FileUrlToPath)
                        && matches!(inner.arguments.as_slice(), [url] if is_import_meta_url(url)))
            }
            _ => false,
        };
        if is_directory {
            self.declare_binding("__dirname", Some(Binding::ModuleDirectory));
        }
    }
}
