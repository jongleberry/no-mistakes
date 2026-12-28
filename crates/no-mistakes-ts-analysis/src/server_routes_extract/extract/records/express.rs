mod children;
use super::object_identifier;
use super::ServerRouteVisitor;
use crate::server_routes_extract::model::ExpressMount;
use crate::text::line_number;
use oxc_ast::ast::{Argument, CallExpression, Expression};

impl ServerRouteVisitor<'_> {
    pub(in crate::server_routes_extract::extract) fn endpoint(
        &self,
        init: &Expression<'_>,
    ) -> Option<(String, Option<String>)> {
        let Expression::CallExpression(call) = init.get_inner_expression() else {
            return None;
        };
        let Expression::StaticMemberExpression(method) = &call.callee else {
            return None;
        };
        if method.property.name != "route" {
            return None;
        }
        Some((
            object_identifier(&method.object)?,
            call.arguments.first().and_then(|arg| self.literal_arg(arg)),
        ))
    }

    pub(super) fn express_routes(
        &mut self,
        call: &CallExpression<'_>,
        binding: &str,
        method: &str,
    ) -> bool {
        if let Some((owner, path)) = self.const_strings.saved_route(binding) {
            // Explicit paths still use the saved binding's own prefixes.
            // Only handler registrations inherit the owner's route directly.
            if call
                .arguments
                .first()
                .is_some_and(|arg| self.literal_arg(arg).is_some())
            {
                return false;
            }
            if let Some(path) = path {
                self.push_route(call, &owner, method, &path);
            } else {
                self.warn_route(call.span.start, "Cannot resolve Express route path");
            }
            return true;
        }
        let [Argument::ArrayExpression(array), _, ..] = call.arguments.as_slice() else {
            return false;
        };
        for element in &array.elements {
            if let Some(path) = self.literal_element(element) {
                self.push_route(call, binding, method, &path);
            } else {
                self.defer_express_path(call, binding, method, element.as_expression());
            }
        }
        true
    }

    fn imported_identifier(&self, arg: Option<&Expression<'_>>) -> Option<String> {
        let Expression::Identifier(id) = arg? else {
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
        argument: Option<&Expression<'_>>,
    ) {
        if let Some(local) = self.imported_identifier(argument) {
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
        let imported_prefix = self.imported_identifier(first.as_expression());
        let required = first
            .as_expression()
            .and_then(|expr| self.required_source(expr));
        // An imported first argument can itself be a router. Keep it as
        // a pathless child until the export is known, and defer the prefix
        // of the remaining children to the same resolver.
        let pathless = rest.is_empty()
            || (literal.is_none() && imported_prefix.is_none() && !self.path_evidence(first));
        for (position, arg) in call.arguments.iter().enumerate() {
            if position == 0 && !pathless && imported_prefix.is_none() {
                continue;
            }
            let prefix = if position == 0 || pathless {
                Some("/".to_owned())
            } else {
                literal.clone()
            };
            let children = self.express_children(arg, position, call.span.start);
            for (child, factory) in children {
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
                        required_prefix: if position > 0 { required.clone() } else { None },
                        line: line_number(self.source, call.span.start),
                        factory,
                        imported_prefix: imported_prefix.clone(),
                    },
                );
            }
        }
    }
    // Unknown expressions are legal middleware. Only withhold the root
    // mount if we have positive evidence for Express's path overload.
    fn path_evidence(&self, arg: &Argument<'_>) -> bool {
        match arg {
            Argument::Identifier(id) => self.const_strings.dynamic_path(id.name.as_str()),
            Argument::TemplateLiteral(_) | Argument::RegExpLiteral(_) => true,
            Argument::CallExpression(call) => {
                self.path_builder(call) || self.const_strings.env_string(call)
            }
            Argument::ArrayExpression(array) => array
                .elements
                .iter()
                .any(|item| self.literal_element(item).is_some()),
            _ => false,
        }
    }
}
