use super::bindings::{import_binding, Binding};
use super::paths::static_string;
use super::visitor_urls::names_relative_file;
use super::{ResourceCallKind, ResourcePath, ResourcePathBase, ResourceVisitor};
use oxc_ast::ast::{Argument, BindingPattern, CallExpression, Expression, VariableDeclarator};

impl ResourceVisitor<'_> {
    fn node_binding(&self, callee: &Expression<'_>) -> Option<Binding> {
        match callee {
            Expression::Identifier(id) => self.binding(id.name.as_str()),
            Expression::StaticMemberExpression(member) => {
                let Expression::Identifier(id) = &member.object else {
                    return None;
                };
                let module = match self.binding(id.name.as_str())? {
                    Binding::PathNamespace => "node:path",
                    Binding::ChildProcessNamespace => "node:child_process",
                    _ => return None,
                };
                import_binding(module, member.property.name.as_str())
            }
            _ => None,
        }
    }

    fn directory_path(&self, expression: &Expression<'_>) -> Option<String> {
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
                    && self.binding("__dirname").is_none() => {}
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
        names_relative_file(&path).then_some(path)
    }

    pub(super) fn bind_script_path(&mut self, declaration: &VariableDeclarator<'_>) {
        let BindingPattern::BindingIdentifier(id) = &declaration.id else {
            return;
        };
        if let Some(path) = declaration
            .init
            .as_ref()
            .and_then(|init| self.directory_path(init))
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
        let value = match script {
            Expression::Identifier(id) => {
                let Some(Binding::ScriptPath(index)) = self.binding(id.name.as_str()) else {
                    return;
                };
                self.script_paths[index].clone()
            }
            _ => {
                let Some(path) = self.directory_path(script) else {
                    return;
                };
                path
            }
        };
        let path = ResourcePath {
            value,
            base: ResourcePathBase::SourceModule,
        };
        self.push_url(ResourceCallKind::ModuleUrl, path, call.span.start);
    }
}
