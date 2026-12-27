use super::{mounted_binding, ServerRouteVisitor};
use crate::server_routes_extract::model::ExpressMount;
use crate::text::line_number;
use oxc_ast::ast::{Argument, CallExpression, Expression};

impl ServerRouteVisitor<'_> {
    fn imported_identifier(&self, arg: &Argument<'_>) -> Option<String> {
        let Argument::Identifier(id) = arg else {
            return None;
        };
        let name = id.name.as_str();
        (self.const_strings.is_unbound(name) && self.hono.value_imports.contains(name))
            .then(|| name.to_owned())
    }

    pub(super) fn defer_express_path(
        &mut self,
        call: &CallExpression<'_>,
        binding: &str,
        method: &str,
    ) {
        if let Some(local) = self.imported_identifier(&call.arguments[0]) {
            let site = self.route_site(call, binding, method, "");
            self.facts.express_paths.push((local, site));
        } else {
            self.warn_route(call.span.start, "Cannot resolve Express route path");
        }
    }

    pub(super) fn express_mount(&mut self, call: &CallExpression<'_>, parent: &str) {
        let Some((first, rest)) = call.arguments.split_first() else {
            return;
        };
        let literal = self.literal_arg(first);
        let imported_prefix = self.imported_identifier(first);
        let (prefix, children) = if literal.is_some() {
            (literal, rest)
        } else if rest.is_empty()
            || matches!(
                first,
                Argument::ArrowFunctionExpression(_) | Argument::FunctionExpression(_)
            )
            || matches!(first, Argument::Identifier(id) if self.framework_for(id.name.as_str()) == super::Framework::Express)
            || self.literal_handler(first)
        {
            (Some("/".to_owned()), call.arguments.as_slice())
        } else {
            (None, rest)
        };
        for arg in children {
            let (child, factory) = match arg {
                Argument::CallExpression(call) => {
                    let Expression::Identifier(id) = &call.callee else {
                        continue;
                    };
                    if id.name == "require" {
                        continue;
                    }
                    (id.name.to_string(), true)
                }
                _ => {
                    let Some(child) = mounted_binding(arg) else {
                        continue;
                    };
                    if self.literal_handler(arg) {
                        continue;
                    }
                    (child, false)
                }
            };
            let index = self.facts.mounts.len();
            self.facts.record_mount(parent, child, "", None);
            self.facts.mounts[index].prefix.clone_from(&prefix);
            // TypeScript import-equals uses the existing CommonJS projection.
            let local = &self.facts.mounts[index].child;
            if !factory
                && !self.hono.value_imports.contains(local)
                && self.facts.imports.iter().any(|i| &i.local == local)
            {
                continue;
            }
            self.facts.express_mounts.insert(
                index,
                ExpressMount {
                    line: line_number(self.source, call.span.start),
                    factory,
                    imported_prefix: imported_prefix.clone(),
                },
            );
        }
    }

    fn literal_handler(&self, arg: &Argument<'_>) -> bool {
        matches!(arg, Argument::Identifier(id) if self.const_strings.is_handler(id.name.as_str()))
    }
}
