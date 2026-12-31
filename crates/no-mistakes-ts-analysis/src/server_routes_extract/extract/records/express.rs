mod children;
use super::super::const_strings::ExpressPath;
use super::object_identifier;
use super::ServerRouteVisitor;
use crate::server_routes_extract::model::ExpressMount;
use crate::text::line_number;
use oxc_ast::ast::{Argument, CallExpression, Expression};

impl ServerRouteVisitor<'_> {
    pub(in crate::server_routes_extract::extract) fn endpoint(
        &self,
        init: &Expression<'_>,
    ) -> Option<(String, Vec<ExpressPath>)> {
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
            object_identifier(&method.object)
                .or_else(|| self.express_chain_owner(&method.object))?,
            self.express_paths(call.arguments.first()),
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
            self.record_express_paths(call, &owner, method, path);
            return true;
        }
        let [arg @ Argument::ArrayExpression(_), _, ..] = call.arguments.as_slice() else {
            return false;
        };
        self.record_express_paths(call, binding, method, self.express_paths(Some(arg)));
        true
    }

    pub(super) fn express_paths(&self, arg: Option<&Argument<'_>>) -> Vec<ExpressPath> {
        let resolve = |literal: Option<String>, expr: Option<&Expression<'_>>| {
            literal
                .map(ExpressPath::Literal)
                .or_else(|| self.imported_identifier(expr).map(ExpressPath::Imported))
                .unwrap_or(ExpressPath::Unknown)
        };
        match arg {
            Some(Argument::ArrayExpression(array)) => array
                .elements
                .iter()
                .map(|item| resolve(self.literal_element(item), item.as_expression()))
                .collect(),
            Some(arg) => vec![resolve(self.literal_arg(arg), arg.as_expression())],
            None => vec![ExpressPath::Unknown],
        }
    }

    pub(super) fn record_express_paths(
        &mut self,
        call: &CallExpression<'_>,
        binding: &str,
        method: &str,
        paths: Vec<ExpressPath>,
    ) {
        for path in paths {
            match path {
                ExpressPath::Literal(value) => self.push_route(call, binding, method, &value),
                ExpressPath::Imported(local) => {
                    let site = self.route_site(call, binding, method, "");
                    self.facts.express_paths.push((local, site));
                }
                ExpressPath::Unknown => {
                    self.warn_route(call.span.start, "Cannot resolve Express route path");
                }
            }
        }
    }

    fn imported_identifier(&self, arg: Option<&Expression<'_>>) -> Option<String> {
        let Expression::Identifier(id) = arg? else {
            return None;
        };
        let name = id.name.as_str();
        if let Some(key) = self.const_strings.import_key(name) {
            return Some(key.to_owned());
        }
        (self.const_strings.is_unbound(name) && self.hono.value_imports.contains(name))
            .then(|| name.to_owned())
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
        // Only a direct require can supply a prefix. require("cors")()
        // is a separate call that returns middleware.
        let unknown_source = required.is_none()
            && matches!(
                first.as_expression().map(Expression::get_inner_expression),
                Some(Expression::CallExpression(loader)) if loader.callee.is_specific_id("require")
            );
        // An imported first argument can itself be a router. Keep it as
        // a pathless child until the export is known, and defer the prefix
        // of the remaining children to the same resolver.
        let pathless = rest.is_empty()
            || (literal.is_none()
                && imported_prefix.is_none()
                && !unknown_source
                && !self.path_evidence(first));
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
