impl Reader<'_> {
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
            if let Some(key) = self
                .scopes
                .iter()
                .rev()
                .find_map(|s| s.fastapi_locals.get(local))
            {
                return super::FastApiRouterRef::Local(key.clone());
            }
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
                    .map_or(super::FastApiRouterRef::Unresolvable, |arg| {
                        self.fastapi_ref(arg)
                    });
                if !matches!(parent, super::FastApiRouterRef::Unresolvable)
                    || !matches!(child, super::FastApiRouterRef::Unresolvable)
                {
                    let prefix = self.fastapi_prefix(call);
                    self.file.fastapi.includes.push(super::FastApiInclude {
                        parent,
                        child,
                        prefix,
                        line,
                    });
                }
                return;
            }
        }
        let callee = match call.func.as_ref() {
            Expr::Name(n) => n.id.as_str(),
            _ => "",
        };
        if matches!(
            callee,
            "isinstance"
                | "type"
                | "len"
                | "repr"
                | "str"
                | "id"
                | "getattr"
                | "hasattr"
                | "dir"
                | "print"
        ) {
            return;
        }
        for arg in call
            .arguments
            .args
            .iter()
            .chain(call.arguments.keywords.iter().map(|kw| &kw.value))
        {
            if let Expr::Name(n) = arg {
                let local = n.id.as_str();
                if self.lookup_binding(local).1 == 0
                    && self
                        .file
                        .fastapi
                        .routers
                        .get(local)
                        .is_some_and(|i| !i.is_app)
                {
                    self.file
                        .fastapi
                        .unfollowed_passes
                        .push((local.to_owned(), line));
                }
            }
        }
    }
}
