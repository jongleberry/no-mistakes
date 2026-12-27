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
