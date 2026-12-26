use super::{
    helpers::{module_export_name, object_identifier},
    ServerRouteVisitor, VERBS,
};
use crate::server_routes_extract::model::Framework;
use oxc_ast::ast::{
    CallExpression, Expression, ImportDeclarationSpecifier, ImportOrExportKind, Program, Statement,
};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(super) struct HonoState {
    // Calls in a chain share their start, but each closing parenthesis is unique.
    starts: HashMap<u32, u32>,
    bindings: HashMap<String, usize>,
    apps: Vec<App>,
    middleware: HashSet<String>,
    value_imports: HashSet<String>,
}

impl HonoState {
    pub(super) fn registration_start(&self, call: &oxc_ast::ast::CallExpression<'_>) -> u32 {
        self.starts
            .get(&call.span.end)
            .map_or(call.span.start, |start| *start)
    }

    pub(super) fn collect_factories(&mut self, program: &Program<'_>) {
        for statement in &program.body {
            let Statement::ImportDeclaration(import) = statement else {
                continue;
            };
            if import.import_kind != ImportOrExportKind::Value {
                continue;
            }
            for specifier in import.specifiers.iter().flatten() {
                let local = match specifier {
                    ImportDeclarationSpecifier::ImportDefaultSpecifier(spec) => &spec.local,
                    ImportDeclarationSpecifier::ImportSpecifier(spec)
                        if spec.import_kind == ImportOrExportKind::Value =>
                    {
                        if import.source.value == "hono/factory"
                            && module_export_name(&spec.imported) == "createMiddleware"
                        {
                            self.middleware.insert(spec.local.name.to_string());
                        }
                        &spec.local
                    }
                    _ => continue,
                };
                self.value_imports.insert(local.name.to_string());
            }
        }
    }

    pub(super) fn handler<'a>(&self, init: &'a Expression<'a>) -> Option<&'a Expression<'a>> {
        let Expression::CallExpression(call) = init else {
            return None;
        };
        let Expression::Identifier(id) = &call.callee else {
            return None;
        };
        if !self.middleware.contains(id.name.as_str()) {
            return None;
        }
        call.arguments.first()?.as_expression()
    }
}

mod registration;

#[derive(Clone)]
struct App {
    owner: String,
    prefix: Option<String>,
    path: Option<String>,
}

impl App {
    fn new(owner: String) -> Self {
        Self {
            owner,
            prefix: Some(String::new()),
            path: Some("/".into()),
        }
    }
}

impl ServerRouteVisitor<'_> {
    pub(super) fn bind_hono_chain(&mut self, name: &str, expr: &Expression<'_>) {
        if let Expression::CallExpression(call) = expr.get_inner_expression() {
            self.record_hono_chain(Some(name), call);
        }
    }

    pub(super) fn resolve_hono_aliases(&mut self) {
        for name in self
            .facts
            .exports
            .values_mut()
            .chain(self.facts.mounts.iter_mut().map(|m| &mut m.child))
        {
            if let Some(&index) = self.hono.bindings.get(name) {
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
            let Expression::StaticMemberExpression(member) = &call.callee else {
                return false;
            };
            let method = member.property.name.as_str();
            if !VERBS.contains(&method)
                && !matches!(
                    method,
                    "use" | "route" | "on" | "mount" | "basePath" | "onError" | "notFound"
                )
            {
                return false;
            }
            steps.push((call, method, member.property.span.start));
            match member.object.get_inner_expression() {
                Expression::CallExpression(inner) => call = inner,
                root => break root,
            }
        };
        let bound = object_identifier(root);
        let mut index = if let Some(name) = &bound {
            if self.const_strings.is_search_params(name)
                || self
                    .facts
                    .bindings
                    .get(name)
                    .is_none_or(|b| b.framework != Framework::Hono)
            {
                return false;
            }
            *self.hono.bindings.entry(name.clone()).or_insert_with(|| {
                self.hono.apps.push(App::new(name.clone()));
                self.hono.apps.len() - 1
            })
        } else {
            let Some(binding) = self
                .binding_from_expr(root)
                .filter(|b| b.framework == Framework::Hono)
            else {
                return false;
            };
            let owner = result
                .map(str::to_owned)
                .unwrap_or_else(|| format!("#hono:{}", outer.span.start));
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
            self.hono.bindings.insert(name.into(), index);
        }
        self.hono.apps[index] = app;
        true
    }
}
