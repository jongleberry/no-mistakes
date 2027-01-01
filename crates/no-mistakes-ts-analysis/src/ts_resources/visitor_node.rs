use super::bindings::{import_binding, Binding};
use super::bindings_require::require_member_binding;
use super::paths::static_string;
use super::visitor_urls::names_relative_file;
use super::{ResourceCallKind, ResourcePath, ResourcePathBase, ResourceVisitor};
use oxc_ast::ast::{Argument, BindingPattern, CallExpression, Expression, VariableDeclarator};

impl ResourceVisitor<'_> {
    pub(super) fn node_binding(&self, callee: &Expression<'_>) -> Option<Binding> {
        match callee {
            Expression::Identifier(id) => self.binding(id.name.as_str()),
            Expression::StaticMemberExpression(member) => {
                let Expression::Identifier(id) = &member.object else {
                    return (!self.is_shadowed("require"))
                        .then(|| require_member_binding(callee))
                        .flatten();
                };
                let module = match self.binding(id.name.as_str())? {
                    Binding::UrlNamespace => "node:url",
                    Binding::PathNamespace => "node:path",
                    Binding::ChildProcessNamespace => "node:child_process",
                    _ => return None,
                };
                import_binding(module, member.property.name.as_str())
            }
            _ => None,
        }
    }

    pub(super) fn directory_path(&self, expression: &Expression<'_>) -> Option<String> {
        self.joined_path(expression)
            .filter(|path| names_relative_file(path))
    }

    // An include directory may be the module directory itself or a parent.
    // Delay the file-name check until we know how a saved path is used.
    pub(super) fn joined_path(&self, expression: &Expression<'_>) -> Option<String> {
        if let Expression::Identifier(id) = expression {
            let Binding::ScriptPath(index) = self.binding(id.name.as_str())? else {
                return None;
            };
            return Some(self.script_paths[index].clone());
        }
        let Expression::CallExpression(call) = expression else {
            return None;
        };
        if self.node_binding(&call.callee) != Some(Binding::DirectoryPath) {
            return None;
        }
        let (base, parts) = call.arguments.split_first()?;
        match base {
            Argument::StaticMemberExpression(member)
                if member.property.name == "dirname"
                    && matches!(member.object, Expression::ImportMeta(_)) => {}
            Argument::Identifier(id)
                if id.name == "__dirname"
                    && !self.is_shadowed("__dirname")
                    && matches!(
                        self.binding("__dirname"),
                        None | Some(Binding::ModuleDirectory)
                    ) => {}
            _ => return None,
        }
        // Filesystem segments are literal, so preserve percent escapes and URL punctuation.
        let mut path = String::new();
        for part in parts {
            let segment = static_string(part)?;
            if segment.starts_with(['/', '\\']) || segment.contains(':') {
                return None;
            }
            if !path.is_empty() {
                path.push('/');
            }
            path.push_str(&segment);
        }
        if path.is_empty() || path == "." {
            return Some(".".into());
        }
        // A bare specifier would let a bundler alias replace a missing script.
        if path != ".." && !path.starts_with("./") && !path.starts_with("../") {
            path.insert_str(0, "./");
        }
        Some(path)
    }

    pub(super) fn bind_script_path(&mut self, declaration: &VariableDeclarator<'_>) {
        let BindingPattern::BindingIdentifier(id) = &declaration.id else {
            return;
        };
        if let Some(path) = declaration
            .init
            .as_ref()
            .filter(|init| matches!(init, Expression::CallExpression(_)))
            .and_then(|init| self.joined_path(init))
        {
            let index = self.script_paths.len();
            self.script_paths.push(path);
            self.declare_binding(id.name.as_str(), Some(Binding::ScriptPath(index)));
        }
    }

    pub(super) fn record_node_script(&mut self, call: &CallExpression<'_>) {
        if self.node_binding(&call.callee) != Some(Binding::SyncLaunch) {
            return;
        }
        let [runtime, Argument::ArrayExpression(argv), ..] = call.arguments.as_slice() else {
            return;
        };
        if static_string(runtime).as_deref() != Some("node") {
            return;
        }
        let Some(script) = argv.elements.first().and_then(|item| item.as_expression()) else {
            return;
        };
        let Some(value) = self.directory_path(script) else {
            return;
        };
        let path = ResourcePath {
            value,
            base: ResourcePathBase::SourceModule,
        };
        self.push_url(ResourceCallKind::ModuleUrl, path, call.span.start);
    }
}
