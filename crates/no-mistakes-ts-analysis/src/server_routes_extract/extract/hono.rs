use super::{helpers::object_identifier, ServerRouteVisitor, VERBS};
use crate::server_routes_extract::model::Framework;
use oxc_ast::ast::{CallExpression, Expression};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(super) struct HonoState {
    // Calls in a chain share their start, but each closing parenthesis is unique.
    starts: HashMap<u32, u32>,
    apps: Vec<App>,
    factories: HashSet<String>,
    namespaces: HashSet<String>,
    value_namespaces: HashSet<String>,
    middleware: HashSet<String>,
    default_function: Option<String>,
    pub(super) value_imports: HashSet<String>,
}

impl HonoState {
    pub(super) fn registration_start(&self, call: &oxc_ast::ast::CallExpression<'_>) -> u32 {
        self.starts
            .get(&call.span.end)
            .map_or(call.span.start, |start| *start)
    }
}

pub(super) mod builders;
mod imports;
mod registration;

fn use_callee<'a>(callee: &'a Expression<'_>) -> Option<(&'a str, Option<&'a str>)> {
    let callee = callee.get_inner_expression();
    if let Some(member) = callee.as_member_expression() {
        let object = member.object().get_identifier_reference()?;
        let key = member.static_property_name()?.as_str()?;
        return Some((object.name.as_str(), Some(key)));
    }
    Some((callee.get_identifier_reference()?.name.as_str(), None))
}

#[derive(Clone)]
struct App {
    owner: String,
    prefix: Option<String>,
    path: Option<String>,
    pending: Option<usize>,
}

impl App {
    fn new(owner: String) -> Self {
        Self {
            owner,
            prefix: Some(String::new()),
            path: Some("/".into()),
            pending: None,
        }
    }
}

impl ServerRouteVisitor<'_> {
    pub(super) fn bind_hono_chain(&mut self, name: &str, expr: &Expression<'_>) {
        match expr.get_inner_expression() {
            Expression::CallExpression(call) => {
                if self.hono_factory(call) {
                    self.const_strings.bind_handler(name);
                }
                self.record_hono_chain(Some(name), call);
            }
            Expression::NewExpression(new) => {
                if let Some(binding) = self
                    .binding_from_expr(expr.get_inner_expression())
                    .filter(|binding| binding.framework == Framework::Hono)
                {
                    let owner = self.hono_owner(Some(name), new.span.start);
                    self.facts.bindings.insert(owner.clone(), binding);
                    self.const_strings.bind_hono(name, self.hono.apps.len());
                    self.hono.apps.push(App::new(owner));
                }
            }
            _ => {}
        }
    }

    fn hono_owner(&self, result: Option<&str>, start: u32) -> String {
        result
            .filter(|_| self.const_strings.module_scope())
            .map(str::to_owned)
            .unwrap_or_else(|| format!("#hono:{start}"))
    }

    pub(super) fn resolve_hono_aliases(&mut self) {
        self.record_hono_exports();
        for name in self
            .facts
            .exports
            .values_mut()
            .chain(self.facts.mounts.iter_mut().map(|m| &mut m.child))
        {
            if let Some(index) = self.const_strings.hono(name) {
                name.clone_from(&self.hono.apps[index].owner);
            }
        }
    }

    pub(super) fn record_hono_chain(
        &mut self,
        result: Option<&str>,
        outer: &CallExpression<'_>,
    ) -> bool {
        if self.hono.starts.contains_key(&outer.span.end) {
            return true;
        }
        let mut steps = Vec::new();
        let mut call = outer;
        let root = loop {
            let Some(member) = call.callee.as_member_expression() else {
                return false;
            };
            let Some((span, method)) = member.static_property_info() else {
                return false;
            };
            let Some(method) = method.as_str() else {
                return false;
            };
            if !VERBS.contains(&method)
                && !matches!(
                    method,
                    "use" | "route" | "on" | "mount" | "basePath" | "onError" | "notFound"
                )
            {
                return false;
            }
            steps.push((call, method, span.start));
            match member.object().get_inner_expression() {
                Expression::CallExpression(inner) => call = inner,
                root => break root,
            }
        };
        let bound = object_identifier(root);
        let mut index = if let Some(name) = &bound {
            let Some(index) = self.const_strings.hono(name) else {
                return false;
            };
            index
        } else {
            let Some(binding) = self
                .binding_from_expr(root)
                .filter(|b| b.framework == Framework::Hono)
            else {
                return false;
            };
            let owner = self.hono_owner(result, outer.span.start);
            self.facts.bindings.insert(owner.clone(), binding);
            self.hono.apps.push(App::new(owner));
            self.hono.apps.len() - 1
        };
        // Aliases share the current path until basePath returns a new app.
        let mut app = self.hono.apps[index].clone();
        for (step, method, start) in steps.into_iter().rev() {
            self.hono.starts.insert(step.span.end, start);
            if method == "basePath" {
                self.hono.apps[index] = app.clone();
                index = self.hono.apps.len();
                self.hono.apps.push(app.clone());
            }
            self.hono_step(&mut app, step, method, start);
        }
        if let Some(name) = result {
            let binding = self.facts.bindings[&app.owner].clone();
            self.facts.bindings.insert(name.into(), binding);
            self.const_strings.bind_hono(name, index);
        }
        self.hono.apps[index] = app;
        true
    }
}
