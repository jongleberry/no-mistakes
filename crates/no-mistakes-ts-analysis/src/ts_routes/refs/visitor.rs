/// One walk over the program for route references and route helper references.
/// Both depend on the same scopes, so they share them.
struct RouteRefVisitor<'a, 's> {
    source: &'s str,
    file: &'s str,
    local_helpers: &'s HashSet<String>,
    fetch_env: &'s crate::fetch_method::FetchMethodEnv<'s, 'a>,
    router: RouterBindings<'a>,
    helpers: RouteHelperBindings,
    /// Set inside a value whose helper calls are already recorded, so that one
    /// navigation does not give a second reference on another line.
    summarized: bool,
    /// Set below a program statement, where a declaration hides a helper.
    nested: bool,
    playwright: PlaywrightRouteFacts,
    route_refs: Vec<RouteRef>,
    helper_refs: Vec<RouteHelperRef>,
    playwright_fixture_callbacks:
        HashMap<u32, (PlaywrightTestOrigin, Vec<(String, PlaywrightFixtureKind)>)>,
}

fn collect_program_refs<'a, 's>(
    program: &Program<'a>,
    source: &'s str,
    file: &str,
    helpers: &[RouteHelper],
    imports: &[RouteHelperImport],
    fetch_env: &'s crate::fetch_method::FetchMethodEnv<'s, 'a>,
) -> (Vec<RouteRef>, Vec<RouteHelperRef>, PlaywrightRouteFacts) {
    let mut router = collect_import_bindings(&program.body);
    let aliases =
        collect_fixture_aliases(&program.body, &|ty| playwright_ts_type_kind(ty, &router));
    router.playwright_type_aliases = Rc::new(aliases);
    collect_router_bindings_for_scope(&program.body, &mut router);
    let local_helpers = helpers
        .iter()
        .map(|helper| helper.name.clone())
        .collect::<HashSet<_>>();
    let mut visitor = RouteRefVisitor {
        source,
        file,
        local_helpers: &local_helpers,
        fetch_env,
        router,
        helpers: collect_route_helper_bindings(helpers, imports),
        summarized: false,
        nested: false,
        playwright: PlaywrightRouteFacts::default(),
        route_refs: Vec::new(),
        helper_refs: Vec::new(),
        playwright_fixture_callbacks: HashMap::new(),
    };
    visitor.visit_program(program);
    let mut helper_refs = visitor.helper_refs;
    helper_refs.sort_by(|a, b| {
        (
            &a.file,
            a.line,
            &a.callee,
            &a.wrapper_pattern,
            &a.method,
            a.kind,
        )
            .cmp(&(
                &b.file,
                b.line,
                &b.callee,
                &b.wrapper_pattern,
                &b.method,
                b.kind,
            ))
    });
    helper_refs.dedup();
    (visitor.route_refs, helper_refs, visitor.playwright)
}

impl<'a> RouteRefVisitor<'a, '_> {
    /// Run `walk` and then drop the bindings it changed. The sets are shared
    /// until something writes to them, so an unchanged scope copies nothing.
    fn scoped(&mut self, walk: impl FnOnce(&mut Self)) {
        let router = self.router.clone();
        let helpers = self.helpers.clone();
        walk(self);
        self.router = router;
        self.helpers = helpers;
    }

    fn hoist(&mut self, statements: &[Statement<'a>]) {
        collect_router_bindings_for_scope(statements, &mut self.router);
        collect_scope_helper_bindings(statements, &mut self.helpers);
    }

    fn walk_function_scope(&mut self, walk: impl FnOnce(&mut Self)) {
        let summarized = std::mem::replace(&mut self.summarized, false);
        self.scoped(walk);
        self.summarized = summarized;
    }

    fn record_value(
        &mut self,
        value: &Expression<'a>,
        offset: u32,
        method: Option<String>,
        kind: RouteRefKind,
    ) {
        push_helper_refs_from_expression(
            value,
            self.source,
            self.file,
            offset as usize,
            method,
            kind,
            &self.helpers,
            self.local_helpers,
            &mut self.helper_refs,
        );
    }

    fn walk_recorded_value(&mut self, walk: impl FnOnce(&mut Self)) {
        let summarized = std::mem::replace(&mut self.summarized, true);
        walk(self);
        self.summarized = summarized;
    }

    fn visit_loop_head(&mut self, left: &ForStatementLeft<'a>, right: &Expression<'a>) {
        self.visit_for_statement_left(left);
        self.visit_expression(right);
    }

    fn bind_fn_params(&mut self, params: &oxc_ast::ast::FormalParameters<'a>, span_start: u32) {
        remove_shadowed_parameters(params, &mut self.router);
        let origin = self.playwright_fixture_callbacks.get(&span_start).cloned();
        bind_playwright_parameters(params, origin.as_ref(), &mut self.router);
        remove_shadowed_helper_parameters(params, &mut self.helpers);
    }

    fn visit_loop_body(&mut self, left: Option<&ForStatementLeft<'a>>, body: &Statement<'a>) {
        self.scoped(|this| {
            if let Some(ForStatementLeft::VariableDeclaration(declaration)) = left {
                collect_router_bindings_from_var_decl(declaration, &mut this.router);
                remove_shadowed_helper_var_bindings(
                    declaration,
                    &mut this.helpers,
                    &HashSet::new(),
                );
            }
            this.visit_statement(body);
        });
    }
}

impl RouteRefVisitor<'_, '_> {
    fn record_playwright_request(&mut self, call: &CallExpression<'_>) -> bool {
        let Some((kind, client)) = classify_playwright_request_call(call, &self.router) else {
            return false;
        };
        let line = byte_offset_to_line(self.source, call.span.start as usize);
        let (method, target) = match kind {
            PlaywrightCallKind::Verb(method) => (
                Some(method),
                classify_playwright_url_arg(&call.arguments, &self.router),
            ),
            PlaywrightCallKind::Fetch => (
                crate::fetch_method::extract_fetch_method(&call.arguments, self.fetch_env),
                classify_playwright_url_arg(&call.arguments, &self.router),
            ),
            PlaywrightCallKind::ComputedMethod => (None, PlaywrightRequestTarget::Unreadable),
        };
        let target = client.resolve(target);
        let origin = client.origin;
        if origin == PlaywrightTestOrigin::Playwright {
            if let PlaywrightRequestTarget::RootRelative(pattern) = &target {
                if !should_skip(pattern) {
                    let route_ref = RouteRef {
                        pattern: pattern.clone(),
                        method,
                        file: self.file.to_string(),
                        line,
                        kind: RouteRefKind::Request,
                    };
                    self.playwright.direct_refs.push(route_ref.clone());
                    self.route_refs.push(route_ref);
                    return true;
                }
            }
        }
        let consume = client.custom_fixture.is_none()
            && !(matches!(origin, PlaywrightTestOrigin::Imported { .. })
                && client.base == ContextBase::Project);
        self.playwright.requests.push(PlaywrightRequestCall {
            file: self.file.to_string(),
            line,
            method,
            target,
            origin,
            custom_fixture: client.custom_fixture,
        });
        consume
    }
}
