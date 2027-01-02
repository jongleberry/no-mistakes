use super::bindings::{proto_load_method, Binding};
use super::bindings_require::require_module;
use super::{
    ResourceCall, ResourceCallKind, ResourceDiagnosticKind, ResourcePath, ResourcePathBase,
    ResourceVisitor,
};
use oxc_ast::ast::{CallExpression, Expression, VariableDeclarator};
use oxc_span::GetSpan;

fn unwrap_parens<'a>(mut expr: &'a Expression<'a>) -> &'a Expression<'a> {
    while let Expression::ParenthesizedExpression(inner) = expr {
        expr = &inner.expression;
    }
    expr
}

#[derive(Clone, Copy)]
enum Loader {
    Grpc,
    ProtobufJs,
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

    fn resolve_proto_callee(&self, callee: &Expression<'_>) -> Option<(Loader, ResourceCallKind)> {
        match unwrap_parens(callee) {
            Expression::Identifier(id) if !self.is_shadowed(id.name.as_str()) => {
                match self.binding(id.name.as_str()) {
                    Some(Binding::ProtoLoaderMethod(kind)) => Some((Loader::Grpc, kind)),
                    Some(Binding::ProtobufMethod(kind)) => Some((Loader::ProtobufJs, kind)),
                    _ => None,
                }
            }
            Expression::StaticMemberExpression(member) => {
                let kind = proto_load_method(member.property.name.as_str())?;
                let loader = match unwrap_parens(&member.object) {
                    Expression::Identifier(obj) if !self.is_shadowed(obj.name.as_str()) => {
                        match self.binding(obj.name.as_str())? {
                            Binding::ProtoLoaderNamespace => Loader::Grpc,
                            Binding::ProtobufNamespace | Binding::ProtobufRootInstance => {
                                Loader::ProtobufJs
                            }
                            _ => return None,
                        }
                    }
                    obj if self.is_protobuf_root_new(obj) => Loader::ProtobufJs,
                    obj if !self.is_shadowed("require") => match require_module(obj)?.as_ref() {
                        "@grpc/proto-loader" => Loader::Grpc,
                        "protobufjs" => Loader::ProtobufJs,
                        _ => return None,
                    },
                    _ => return None,
                };
                Some((loader, kind))
            }
            _ => None,
        }
    }

    fn push_proto_call(&mut self, kind: ResourceCallKind, path: ResourcePath, offset: u32) {
        self.facts.calls.push(ResourceCall {
            url_start: None,
            kind,
            path,
            cwd: None,
            line: crate::text::byte_offset_to_line(self.source, offset as usize) as usize,
            function_scope: self.current_scope(),
            function_scope_id: self.current_scope_id(),
        });
    }

    pub(super) fn record_proto_resource(&mut self, call: &CallExpression<'_>) -> bool {
        let Some((loader, kind)) = self.resolve_proto_callee(&call.callee) else {
            return false;
        };
        let base = match loader {
            Loader::Grpc => self.proto_search_base(call.arguments.get(1)),
            Loader::ProtobufJs => Some(ResourcePathBase::AnalysisRoot),
        };
        let record = |visitor: &mut Self, expr: Option<&Expression<'_>>| {
            let path = expr
                .and_then(|expr| visitor.static_proto_path(expr))
                .and_then(|mut path| {
                    if path.base == ResourcePathBase::AnalysisRoot
                        && super::visitor_urls::names_relative_file(&path.value)
                    {
                        path.base = base.clone()?;
                    }
                    Some(path)
                });
            if let (Some(expr), Some(path)) = (expr, path) {
                visitor.push_proto_call(kind, path, call.span.start);
                visitor.read_arguments.push(expr.span());
            } else {
                visitor.emit_diagnostic(ResourceDiagnosticKind::DynamicPath, call.span.start);
            }
        };
        let argument = call.arguments.first();
        match argument
            .and_then(|arg| arg.as_expression())
            .map(Expression::without_parentheses)
        {
            Some(Expression::ArrayExpression(array)) => {
                for item in &array.elements {
                    record(self, item.as_expression());
                }
            }
            expr => record(self, expr),
        }
        true
    }
}
