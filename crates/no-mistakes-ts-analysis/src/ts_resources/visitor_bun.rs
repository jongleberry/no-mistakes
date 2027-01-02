use super::bindings::Binding;
use super::{ResourceCall, ResourceCallKind, ResourcePath, ResourcePathBase, ResourceVisitor};
use no_mistakes_ts_facts::ast::property_key_name;
use oxc_ast::ast::{Argument, CallExpression, Expression, ObjectPropertyKind};
use oxc_span::GetSpan;

impl ResourceVisitor<'_> {
    pub(super) fn record_bun_resource(&mut self, call: &CallExpression<'_>) -> bool {
        let method = match &call.callee {
            Expression::Identifier(id) => match self.binding(id.name.as_str()) {
                Some(Binding::BunFile) => "file",
                Some(Binding::BunServe) => "serve",
                _ => return false,
            },
            Expression::StaticMemberExpression(member)
                if matches!(&member.object, Expression::Identifier(id) if id.name == "Bun")
                    && !self.is_shadowed("Bun")
                    && self.binding("Bun").is_none() =>
            {
                member.property.name.as_str()
            }
            _ => return false,
        };
        match method {
            "file" => {
                let Some(arg) = call.arguments.first() else {
                    return true;
                };
                if let Some(path) = self.static_resource_path(arg) {
                    if !path.value.contains("://") {
                        self.read_arguments.push(arg.span());
                        self.bun_resource(ResourceCallKind::ReadFile, path, call.span.start);
                    }
                } else {
                    self.emit_diagnostic(
                        super::ResourceDiagnosticKind::DynamicPath,
                        call.span.start,
                    );
                }
            }
            "serve" if !self.html.is_empty() => self.bun_routes(call),
            _ => return false,
        }
        true
    }

    fn bun_routes(&mut self, call: &CallExpression<'_>) {
        let Some(Argument::ObjectExpression(options)) = call.arguments.first() else {
            return;
        };
        for option in &options.properties {
            let ObjectPropertyKind::ObjectProperty(prop) = option else {
                continue;
            };
            if property_key_name(&prop.key).as_deref() != Some("routes") {
                continue;
            }
            let Expression::ObjectExpression(routes) = prop.value.get_inner_expression() else {
                continue;
            };
            for route in &routes.properties {
                let ObjectPropertyKind::ObjectProperty(route) = route else {
                    continue;
                };
                let Expression::Identifier(page) = route.value.get_inner_expression() else {
                    continue;
                };
                let name = page.name.as_str();
                if self.binding(name) == Some(Binding::HtmlBundle) {
                    self.bun_resource(
                        ResourceCallKind::HtmlBundle,
                        ResourcePath {
                            value: self.html[name].clone(),
                            base: ResourcePathBase::SourceModule,
                        },
                        page.span.start,
                    );
                }
            }
        }
    }

    fn bun_resource(&mut self, kind: ResourceCallKind, path: ResourcePath, offset: u32) {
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
}
