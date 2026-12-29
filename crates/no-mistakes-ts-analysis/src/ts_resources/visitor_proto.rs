use super::bindings::{proto_load_method, Binding};
use super::bindings_require::require_module;
use super::{
    ResourceCall, ResourceCallKind, ResourceDiagnosticKind, ResourcePath, ResourceVisitor,
};
use oxc_ast::ast::{Argument, CallExpression, Expression, VariableDeclarator};
use oxc_span::GetSpan;

fn unwrap_parens<'a>(mut expr: &'a Expression<'a>) -> &'a Expression<'a> {
    while let Expression::ParenthesizedExpression(inner) = expr {
        expr = &inner.expression;
    }
    expr
}

impl ResourceVisitor<'_> {
    fn is_protobuf_root_new(&self, expr: &Expression<'_>) -> bool {
        let Expression::NewExpression(new) = unwrap_parens(expr) else {
            return false;
        };
        match unwrap_parens(&new.callee) {
            Expression::Identifier(id) => {
                !self.is_shadowed(id.name.as_str())
                    && self.binding(id.name.as_str()) == Some(Binding::ProtobufRootConstructor)
            }
            Expression::StaticMemberExpression(member) if member.property.name == "Root" => {
                match unwrap_parens(&member.object) {
                    Expression::Identifier(obj) => {
                        !self.is_shadowed(obj.name.as_str())
                            && self.binding(obj.name.as_str()) == Some(Binding::ProtobufNamespace)
                    }
                    obj => {
                        !self.is_shadowed("require")
                            && require_module(obj).as_deref() == Some("protobufjs")
                    }
                }
            }
            _ => false,
        }
    }

    pub(super) fn bind_protobuf_root(&mut self, declaration: &VariableDeclarator<'_>) {
        let oxc_ast::ast::BindingPattern::BindingIdentifier(id) = &declaration.id else {
            return;
        };
        if declaration
            .init
            .as_ref()
            .is_some_and(|init| self.is_protobuf_root_new(init))
        {
            self.declare_binding(id.name.as_str(), Some(Binding::ProtobufRootInstance));
        }
    }

    fn resolve_proto_callee(&self, callee: &Expression<'_>) -> Option<ResourceCallKind> {
        match unwrap_parens(callee) {
            Expression::Identifier(id) if !self.is_shadowed(id.name.as_str()) => {
                match self.binding(id.name.as_str()) {
                    Some(Binding::ProtoLoaderMethod(kind)) => Some(kind),
                    _ => None,
                }
            }
            Expression::StaticMemberExpression(member) => {
                let kind = proto_load_method(member.property.name.as_str())?;
                match unwrap_parens(&member.object) {
                    Expression::Identifier(obj) if !self.is_shadowed(obj.name.as_str()) => {
                        matches!(
                            self.binding(obj.name.as_str()),
                            Some(
                                Binding::ProtoLoaderNamespace
                                    | Binding::ProtobufNamespace
                                    | Binding::ProtobufRootInstance
                            )
                        )
                        .then_some(kind)
                    }
                    obj if self.is_protobuf_root_new(obj) => Some(kind),
                    obj if !self.is_shadowed("require") => matches!(
                        require_module(obj).as_deref(),
                        Some("@grpc/proto-loader" | "protobufjs")
                    )
                    .then_some(kind),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    fn push_proto_call(&mut self, kind: ResourceCallKind, path: ResourcePath, offset: u32) {
        self.facts.calls.push(ResourceCall {
            kind,
            path,
            cwd: None,
            line: crate::text::byte_offset_to_line(self.source, offset as usize) as usize,
            function_scope: self.current_scope(),
            function_scope_id: self.current_scope_id(),
        });
    }

    pub(super) fn record_proto_resource(&mut self, call: &CallExpression<'_>) -> bool {
        let Some(kind) = self.resolve_proto_callee(&call.callee) else {
            return false;
        };
        match call.arguments.first() {
            None => self.emit_diagnostic(ResourceDiagnosticKind::DynamicPath, call.span.start),
            Some(Argument::ArrayExpression(array)) => {
                self.read_argument = Some(array.span);
                for element in &array.elements {
                    match element
                        .as_expression()
                        .and_then(|expr| self.static_proto_path(expr))
                    {
                        Some(path) => self.push_proto_call(kind, path, call.span.start),
                        None => self
                            .emit_diagnostic(ResourceDiagnosticKind::DynamicPath, call.span.start),
                    }
                }
            }
            Some(arg) => match arg
                .as_expression()
                .and_then(|expr| self.static_proto_path(expr))
            {
                Some(path) => {
                    self.read_argument = Some(arg.span());
                    self.push_proto_call(kind, path, call.span.start);
                }
                None => self.emit_diagnostic(ResourceDiagnosticKind::DynamicPath, call.span.start),
            },
        }
        true
    }
}
