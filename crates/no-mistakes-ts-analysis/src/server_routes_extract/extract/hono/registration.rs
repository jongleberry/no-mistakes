use super::{App, CallExpression, ServerRouteVisitor, VERBS};
use crate::server_routes_extract::{
    extract::helpers::mounted_binding,
    model::{HonoImport, MountSite},
    normalize::join_paths_for_matching,
};
use oxc_ast::ast::Argument;

impl App {
    fn resolve(&self, path: &str) -> Option<String> {
        Some(join_paths_for_matching(self.prefix.as_deref()?, path))
    }
}

impl ServerRouteVisitor<'_> {
    pub(super) fn hono_step(
        &mut self,
        app: &mut App,
        call: &CallExpression<'_>,
        method: &str,
        start: u32,
    ) {
        let args = call.arguments.as_slice();
        let path = args.first().and_then(|arg| self.literal_arg(arg));
        if path.is_some() && VERBS.contains(&method) || matches!(method, "use" | "basePath" | "on")
        {
            app.pending = None;
        }
        match method {
            "onError" | "notFound" => {}
            "basePath" => {
                if path.is_none() {
                    self.warn_route(start, "Cannot resolve Hono basePath");
                }
                app.prefix = path.and_then(|p| app.resolve(&p));
                app.path = Some("/".into());
            }
            "on" => {
                let methods = self.hono_literals(args.first(), start);
                let paths = self.hono_literals(args.get(1), start);
                app.path = paths.last().cloned().flatten();
                if args.len() < 3 {
                    return;
                }
                for verb in methods.iter().flatten() {
                    for path in paths.iter().flatten() {
                        self.hono_route(app, call, verb, path);
                    }
                }
            }
            "mount" => {
                if let Some(path) = path {
                    self.hono_route(app, call, "all", &join_paths_for_matching(&path, "*"));
                } else {
                    self.warn_route(start, "Cannot resolve Hono mount path");
                }
            }
            "route" => {
                if path.is_none() {
                    self.warn_route(start, "Cannot resolve Hono mount path");
                }
                if let Some(child) = args.get(1).and_then(|arg| self.hono_child(arg)) {
                    self.facts.hono_mount_lines.insert(
                        self.facts.mounts.len(),
                        crate::text::line_number(self.source, start),
                    );
                    self.facts.mounts.push(MountSite {
                        parent: app.owner.clone(),
                        child,
                        prefix: path.and_then(|p| app.resolve(&p)),
                    });
                } else {
                    self.warn_route(start, "Cannot resolve Hono child app");
                }
            }
            _ => {
                if let Some(path) = path {
                    app.path = Some(path);
                    // A string alone only selects the path for subsequent handlers.
                    if args.len() == 1 {
                        return;
                    }
                } else if self.handler_first(args, method) {
                    if method == "use" {
                        app.path = Some("*".into());
                    }
                } else {
                    app.pending = None;
                    app.path = None;
                    self.warn_route(start, "Cannot resolve Hono route path");
                }
                let verb = if method == "use" { "all" } else { method };
                self.hono_verb(app, call, verb);
            }
        }
    }

    fn hono_verb(&mut self, app: &mut App, call: &CallExpression<'_>, verb: &str) {
        let Some(prefix) = &app.prefix else { return };
        if let Some(Argument::Identifier(id)) = call.arguments.first() {
            if self.hono.value_imports.contains(id.name.as_str())
                && self.const_strings.is_unbound(id.name.as_str())
            {
                let previous = app.pending.replace(self.facts.hono_imports.len());
                self.facts.hono_imports.push(HonoImport {
                    local: id.name.to_string(),
                    prefix: prefix.clone(),
                    previous,
                    fallback: app.path.clone(),
                    select_only: call.arguments.len() == 1,
                    sites: Vec::new(),
                });
            }
        }
        if let Some(index) = app.pending {
            let site = self.route_site(call, &app.owner, verb, "");
            self.facts.hono_imports[index].sites.push(site);
        } else if let Some(path) = &app.path {
            self.hono_route(app, call, verb, path);
        }
    }

    fn hono_child(&mut self, arg: &Argument<'_>) -> Option<String> {
        if let Argument::CallExpression(call) = arg {
            let name = format!("#hono:{}", call.span.start);
            return self.record_hono_chain(Some(&name), call).then_some(name);
        }
        let name = mounted_binding(arg)?;
        Some(
            self.const_strings
                .hono(&name)
                .map_or(name, |index| self.hono.apps[index].owner.clone()),
        )
    }

    fn handler_first(&self, args: &[Argument<'_>], method: &str) -> bool {
        match args.first() {
            Some(Argument::ArrowFunctionExpression(_) | Argument::FunctionExpression(_)) => true,
            Some(Argument::CallExpression(call)) => {
                // use(factory()) accepts arbitrary middleware. Verbs need evidence
                // because a path builder would otherwise reuse the previous path.
                match call.callee.get_inner_expression() {
                    oxc_ast::ast::Expression::Identifier(id) => {
                        let name = id.name.as_str();
                        (method == "use" && name != "String")
                            || (self.const_strings.is_unbound(name)
                                && self.hono.factories.contains(name))
                    }
                    _ => method == "use",
                }
            }
            Some(Argument::Identifier(id)) => {
                let name = id.name.as_str();
                self.const_strings.is_handler(name)
                    || (self.const_strings.is_unbound(name)
                        && (self.hono.value_imports.contains(name)
                            || self.named_handler_query_params.contains_key(name)))
            }
            Some(Argument::StaticMemberExpression(_)) => method == "use" && args.len() == 1,
            _ => false,
        }
    }

    fn hono_route(&mut self, app: &App, call: &CallExpression<'_>, method: &str, path: &str) {
        if let Some(full) = app.resolve(path) {
            self.push_route(call, &app.owner, method, &full);
        }
    }

    fn hono_literals(&mut self, arg: Option<&Argument<'_>>, start: u32) -> Vec<Option<String>> {
        let values = match arg {
            Some(Argument::ArrayExpression(array)) => array
                .elements
                .iter()
                .map(|e| self.literal_element(e))
                .collect(),
            _ => vec![arg.and_then(|a| self.literal_arg(a))],
        };
        if values.is_empty() || values.iter().any(Option::is_none) {
            self.warn_route(start, "Cannot resolve Hono on method or path");
        }
        values
    }
}
