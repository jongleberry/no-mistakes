use super::{
    commonjs::server_module_from_require,
    helpers::{binding_names, method_name},
    ServerRouteVisitor,
};
use crate::server_routes_extract::model::{Binding, Framework, RouteSite};
use crate::text::line_number;
use no_mistakes_ts_facts::ast::{js_literal, property_key_name, template_quasi_text};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    BindingPattern, CallExpression, Expression, ObjectExpression, ObjectProperty,
    ObjectPropertyKind, PropertyKey,
};
use std::collections::HashSet;

const BUN_SERVE_BINDING: &str = "Bun.serve";

#[derive(Default)]
pub(super) struct BunServeState {
    pub(super) bun_module_names: HashSet<String>,
    pub(super) bun_serve_names: HashSet<String>,
    shadowed_bun: bool,
    shadowed_global_this: bool,
}

impl BunServeState {
    pub(super) fn note_binding(&mut self, name: &str) {
        if name == "Bun" {
            self.shadowed_bun = true;
        } else if name == "globalThis" {
            self.shadowed_global_this = true;
        }
    }

    pub(super) fn note_pattern(&mut self, pattern: &BindingPattern<'_>) {
        for name in binding_names(pattern) {
            self.note_binding(&name);
        }
    }
}

impl ServerRouteVisitor<'_> {
    pub(super) fn record_bun_serve(&mut self, call: &CallExpression<'_>) {
        if !self.is_bun_serve_call(call) {
            return;
        }
        let Some(first) = call.arguments.first().and_then(|arg| arg.as_expression()) else {
            return;
        };
        let Expression::ObjectExpression(options) = unwrap_ts_wrappers(first) else {
            return;
        };
        let Some(routes_obj) = options.properties.iter().find_map(|prop| match prop {
            ObjectPropertyKind::ObjectProperty(property)
                if property_key_name(&property.key).as_deref() == Some("routes") =>
            {
                match unwrap_ts_wrappers(&property.value) {
                    Expression::ObjectExpression(obj) => Some(obj),
                    _ => None,
                }
            }
            _ => None,
        }) else {
            return;
        };
        let before = self.facts.routes.len();
        self.record_bun_route_entries(routes_obj);
        if self.facts.routes.len() > before {
            self.facts
                .bindings
                .entry(BUN_SERVE_BINDING.to_string())
                .or_insert_with(|| Binding::new(Framework::Bun, None));
        }
    }

    fn is_bun_serve_call(&self, call: &CallExpression<'_>) -> bool {
        let callee = unwrap_ts_wrappers(&call.callee);
        if let Expression::Identifier(id) = callee {
            return self.bun.bun_serve_names.contains(id.name.as_str());
        }
        let Some(member) = callee.as_member_expression() else {
            return false;
        };
        if no_mistakes_ts_facts::ast::member_property_name(member).as_deref() != Some("serve") {
            return false;
        }
        let object = unwrap_ts_wrappers(member.object());
        if server_module_from_require(object).as_deref() == Some("bun") {
            return true;
        }
        match object {
            Expression::Identifier(id) if self.bun.bun_module_names.contains(id.name.as_str()) => {
                true
            }
            Expression::Identifier(id) if id.name == "Bun" => !self.bun.shadowed_bun,
            _ => {
                !self.bun.shadowed_global_this
                    && object.as_member_expression().is_some_and(|inner| {
                        no_mistakes_ts_facts::ast::member_property_name(inner).as_deref()
                            == Some("Bun")
                            && matches!(
                                unwrap_ts_wrappers(inner.object()),
                                Expression::Identifier(id) if id.name == "globalThis"
                            )
                    })
            }
        }
    }

    fn record_bun_route_entries(&mut self, routes_obj: &ObjectExpression<'_>) {
        for prop in &routes_obj.properties {
            let ObjectPropertyKind::ObjectProperty(entry) = prop else {
                continue;
            };
            let Some(raw_path) = self.bun_route_key(&entry.key) else {
                continue;
            };
            if !raw_path.starts_with('/') {
                continue;
            }
            let value = unwrap_ts_wrappers(&entry.value);
            if matches!(value, Expression::BooleanLiteral(b) if !b.value) {
                continue;
            }
            if let Expression::ObjectExpression(methods_obj) = value {
                self.record_bun_method_map(&raw_path, methods_obj);
            } else {
                self.push_bun_route(entry, "all", &raw_path, &entry.value);
            }
        }
    }

    fn record_bun_method_map(&mut self, raw_path: &str, methods_obj: &ObjectExpression<'_>) {
        for prop in &methods_obj.properties {
            let ObjectPropertyKind::ObjectProperty(method_prop) = prop else {
                continue;
            };
            let value = unwrap_ts_wrappers(&method_prop.value);
            if matches!(value, Expression::BooleanLiteral(b) if !b.value) {
                continue;
            }
            let Some(key) = property_key_name(&method_prop.key) else {
                continue;
            };
            let lower = key.to_ascii_lowercase();
            if !matches!(
                lower.as_str(),
                "get" | "post" | "put" | "patch" | "delete" | "head" | "options" | "all"
            ) {
                continue;
            }
            self.push_bun_route(method_prop, &lower, raw_path, &method_prop.value);
        }
    }

    fn push_bun_route(
        &mut self,
        entry: &ObjectProperty<'_>,
        method: &str,
        raw_path: &str,
        handler: &Expression<'_>,
    ) {
        let query_params = self.query_params_from_handler(handler);
        self.facts.routes.push(RouteSite {
            file: self.path.to_path_buf(),
            line: line_number(self.source, entry.span.start),
            binding: BUN_SERVE_BINDING.to_string(),
            method: method_name(method),
            raw_path: raw_path.to_string(),
            path: raw_path.to_string(),
            query_params,
            framework: Framework::Bun,
        });
    }

    fn bun_route_key(&self, key: &PropertyKey<'_>) -> Option<String> {
        match key {
            PropertyKey::StaticStringLiteral(value) | PropertyKey::StringLiteral(value) => {
                Some(js_literal(value).into_owned())
            }
            PropertyKey::TemplateLiteral(tpl) if tpl.expressions.is_empty() => Some(
                tpl.quasis
                    .iter()
                    .filter_map(|q| q.value.cooked.map(|_| template_quasi_text(q)))
                    .collect(),
            ),
            PropertyKey::Identifier(id) => self.const_strings.get(id.name.as_str()).cloned(),
            _ => None,
        }
    }
}
