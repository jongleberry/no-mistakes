impl Reader<'_> {
    // Factory evidence belongs to decorators only. All other readers see
    // an ordinary assignment shadowing any prior import.
    fn bind_route_value(&mut self, name: &str, marker: &str) {
        if marker == super::FACTORY {
            self.bind(name, None);
            self.scopes
                .last_mut()
                .expect("scope")
                .factories
                .insert(name.into());
        } else {
            self.bind(name, Some(marker.into()));
        }
    }

    fn factory_result(&self, expr: &Expr) -> bool {
        let Expr::Name(name) = expr else { return false };
        let local = name.id.as_str();
        let (_, owner) = self.lookup_binding(local);
        let scope = if owner == 0 {
            self.scopes
                .iter()
                .rev()
                .find(|s| s.global_writes.contains_key(local))
                .unwrap_or(&self.scopes[0])
        } else {
            &self.scopes[owner]
        };
        scope.factories.contains(local)
    }

    fn route_receiver_target<'s>(
        &mut self,
        call: &ruff_python_ast::ExprCall,
        targets: &'s [Expr],
    ) -> Option<Marked<'s>> {
        let tag = self.route_receiver(call)?;
        if self.scopes.len() == 1 {
            let qualified = self.qualified(&call.func);
            let is_app = matches!(qualified.as_deref(), Some("fastapi.FastAPI"));
            let is_router = matches!(
                qualified.as_deref(),
                Some("fastapi.APIRouter" | "fastapi.routing.APIRouter")
            );
            if is_app || is_router {
                let prefix = self.fastapi_prefix(call);
                let info = super::FastApiRouterInfo { is_app, prefix };
                for target in targets {
                    if let Expr::Name(name) = target {
                        self.file
                            .fastapi
                            .routers
                            .insert(name.id.to_string(), info.clone());
                    }
                }
            }
        }
        Some((targets, tag.into(), vec![]))
    }

    fn fastapi_line(&self, offset: usize) -> usize {
        self.file.newlines.partition_point(|end| *end < offset) + 1
    }

    fn fastapi_prefix(&self, call: &ruff_python_ast::ExprCall) -> super::FastApiPrefix {
        match call.arguments.find_keyword("prefix") {
            None => super::FastApiPrefix::Literal(String::new()),
            Some(kw) => match self.route_string(&kw.value) {
                Some(p) => super::FastApiPrefix::Literal(p),
                None => super::FastApiPrefix::Unreadable(self.fastapi_line(kw.start().to_usize())),
            },
        }
    }

    fn fastapi_ref(&self, expr: &Expr) -> super::FastApiRouterRef {
        if let Expr::Name(name) = expr {
            let local = name.id.as_str();
            if self.lookup_binding(local).1 == 0 && self.file.fastapi.routers.contains_key(local) {
                return super::FastApiRouterRef::Local(local.to_owned());
            }
        }
        match self.qualified(expr) {
            Some(q) if !q.starts_with('<') => super::FastApiRouterRef::Qualified(q),
            _ => super::FastApiRouterRef::Unresolvable,
        }
    }

    fn fastapi_call(&mut self, call: &ruff_python_ast::ExprCall) {
        let line = self.fastapi_line(call.start().to_usize());
        if let Expr::Attribute(attr) = call.func.as_ref() {
            if attr.attr.as_str() == "include_router" {
                let parent = self.fastapi_ref(&attr.value);
                let child = call
                    .arguments
                    .find_argument_value("router", 0)
                    .map_or(super::FastApiRouterRef::Unresolvable, |arg| self.fastapi_ref(arg));
                if !matches!(parent, super::FastApiRouterRef::Unresolvable) {
                    let prefix = self.fastapi_prefix(call);
                    self.file.fastapi.includes.push(super::FastApiInclude { parent, child, prefix, line });
                }
                return;
            }
        }
        let callee = match call.func.as_ref() { Expr::Name(n) => n.id.as_str(), _ => "" };
        if matches!(callee, "isinstance" | "type" | "len" | "repr" | "str" | "id" | "getattr" | "hasattr" | "dir" | "print") {
            return;
        }
        for arg in call.arguments.args.iter().chain(call.arguments.keywords.iter().map(|kw| &kw.value)) {
            if let Expr::Name(n) = arg {
                let local = n.id.as_str();
                if self.lookup_binding(local).1 == 0 && self.file.fastapi.routers.get(local).is_some_and(|i| !i.is_app) {
                    self.file.fastapi.unfollowed_passes.push((local.to_owned(), line));
                }
            }
        }
    }

    fn route_receiver(&self, call: &ruff_python_ast::ExprCall) -> Option<&'static str> {
        if self.router_constructor(call) || self.router_factory(call) {
            return Some("<router>");
        }
        // An imported factory can return a router, but the call alone
        // cannot establish an HTTP edge.
        self.qualified(&call.func)
            .filter(|name| !name.starts_with('<'))
            .map(|_| super::FACTORY)
    }

    fn router_constructor(&self, call: &ruff_python_ast::ExprCall) -> bool {
        matches!(
            self.qualified(&call.func).as_deref(),
            Some(
                "fastapi.FastAPI"
                    | "fastapi.APIRouter"
                    | "fastapi.routing.APIRouter"
                    | "flask.Flask"
                    | "flask.Blueprint"
                    | "starlette.applications.Starlette"
                    | "starlette.routing.Router"
            )
        )
    }

    // Only a direct, undecorated return with no arguments or local bindings
    // can be interpreted using the caller's module scope.
    fn router_factory(&self, call: &ruff_python_ast::ExprCall) -> bool {
        let Expr::Name(name) = &*call.func else {
            return false;
        };
        if self.scopes.len() != 1 || !call.arguments.is_empty() {
            return false;
        }
        let name = name.id.as_str();
        let Some(position) = self.file.functions.get(name) else {
            return false;
        };
        let function = self.definitions[position];
        if function.is_async
            || !function.decorator_list.is_empty()
            || !function.parameters.is_empty()
            || self
                .file
                .bound
                .get(name)
                .is_some_and(|start| *start < self.file.stars.len())
        {
            return false;
        }
        let [Stmt::Return(ret)] = function.body.as_slice() else {
            return false;
        };
        matches!(ret.value.as_deref(), Some(Expr::Call(inner)) if self.router_constructor(inner))
    }
}
