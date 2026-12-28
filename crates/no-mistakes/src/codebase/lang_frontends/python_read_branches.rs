impl<'a> Reads<'_, 'a> {
    fn conditional(&mut self, branch: &'a ruff_python_ast::StmtIf) {
        self.visit_expr(&branch.test);
        let incoming = self.imports.clone();
        self.visit_body(&branch.body);
        let mut common = std::mem::replace(&mut self.imports, incoming);
        for clause in &branch.elif_else_clauses {
            if let Some(test) = &clause.test {
                self.visit_expr(test);
            }
            // Only effects of evaluating the conditions reach a later arm.
            let next = self.imports.clone();
            self.visit_body(&clause.body);
            intersect(&mut common, &self.imports, &mut self.clients);
            self.imports = next;
        }
        if branch
            .elif_else_clauses
            .last()
            .is_none_or(|c| c.test.is_some())
        {
            intersect(&mut common, &self.imports, &mut self.clients);
        }
        self.imports = common;
    }
}

// After a join, only an unambiguous binding proves a file read. Absence
// normally means unknown, except for the two implicit Python names.
fn intersect(
    common: &mut BTreeMap<String, String>,
    other: &BTreeMap<String, String>,
    clients: &mut clients::Clients,
) {
    let alternatives = clients.alternatives(common, other);
    for name in ["open", "__file__"] {
        if common.get(name) != other.get(name)
            && !common.get(name).is_some_and(|s| clients::may_be_client(s))
        {
            common.insert(name.to_owned(), String::new());
        }
    }
    // Preserve possible clients from either arm, including a binding
    // introduced only by a later arm. A marker never proves a route.
    for (key, value) in other {
        if clients::may_be_client(value) && common.get(key) != Some(value) {
            common.insert(key.clone(), clients::POSSIBLE_CLIENT.into());
        }
    }
    common.retain(|key, value| {
        if value == clients::POSSIBLE_CLIENT || other.get(key) == Some(value) {
            return true;
        }
        if clients::may_be_client(value) {
            *value = clients::POSSIBLE_CLIENT.into();
            return true;
        }
        matches!(key.as_str(), "open" | "__file__")
    });
    common.extend(alternatives);
}

impl<'a> Reads<'_, 'a> {
    fn match_branches(&mut self, branch: &'a ruff_python_ast::StmtMatch) {
        self.visit_expr(&branch.subject);
        let incoming = self.imports.clone();
        let mut exits = None;
        let mut exhaustive = false;
        for case in &branch.cases {
            self.imports.clone_from(&incoming);
            self.visit_match_case(case);
            exhaustive |= case.guard.is_none()
                && matches!(&case.pattern, Pattern::MatchAs(p) if p.pattern.is_none());
            if let Some(common) = &mut exits {
                self.join_exit(common);
            } else {
                exits = Some(self.imports.clone());
            }
        }
        if let Some(mut common) = exits {
            if !exhaustive {
                self.imports = incoming;
                self.join_exit(&mut common);
            }
            self.imports = common;
        }
    }

    fn with_branches(&mut self, branch: &'a ruff_python_ast::StmtWith) {
        for item in &branch.items {
            self.visit_with_item(item);
        }
        // __exit__ can suppress an exception after any prefix of the body.
        let mut exits = self.imports.clone();
        for stmt in &branch.body {
            exits.extend(self.clients.alternatives(&exits, &self.imports));
            self.visit_stmt(stmt);
        }
        self.imports
            .extend(self.clients.alternatives(&exits, &self.imports));
    }

    fn try_branches(&mut self, branch: &'a ruff_python_ast::StmtTry) {
        // A handler can start after any prefix of the protected body.
        let mut interrupted = self.imports.clone();
        for stmt in &branch.body {
            self.visit_stmt(stmt);
            self.join_exit(&mut interrupted);
        }
        let mut pending = (!branch.finalbody.is_empty()).then(|| interrupted.clone());
        self.protected_body(&branch.orelse, &mut pending);
        let mut exits = self.imports.clone();
        for handler in &branch.handlers {
            self.imports.clone_from(&interrupted);
            self.handler_exit(handler, &mut pending);
            self.join_exit(&mut exits);
            // Several exception groups can be handled in a single execution.
            if branch.is_star {
                self.join_exit(&mut interrupted);
            }
        }
        self.imports = exits;
        if let Some(mut pending) = pending {
            // Unhandled exceptions in the body, else or handlers also run finally.
            self.join_exit(&mut pending);
            self.imports = pending;
        }
        self.visit_body(&branch.finalbody);
    }

    fn handler_exit(
        &mut self,
        handler: &'a ExceptHandler,
        interrupted: &mut Option<BTreeMap<String, String>>,
    ) {
        let ExceptHandler::ExceptHandler(handler) = handler;
        if let Some(expr) = &handler.type_ {
            self.visit_expr(expr);
        }
        if let Some(name) = &handler.name {
            self.hide(name.as_str());
        }
        self.protected_body(&handler.body, interrupted);
        if let Some(name) = &handler.name {
            self.delete(name.as_str());
        }
    }

    fn protected_body(&mut self, body: &'a [Stmt], pending: &mut Option<BTreeMap<String, String>>) {
        for stmt in body {
            self.visit_stmt(stmt);
            if let Some(exits) = pending {
                self.join_exit(exits);
            }
        }
    }

    fn join_exit(&mut self, common: &mut BTreeMap<String, String>) {
        // The old sequential walk retained concrete receivers. A possible
        // client marker alone drops literal requests after these statements.
        let receivers: Vec<_> = common
            .iter()
            .chain(&self.imports)
            .filter(|(_, value)| {
                clients::may_be_client(value) && *value != clients::POSSIBLE_CLIENT
            })
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect();
        intersect(common, &self.imports, &mut self.clients);
        common.extend(receivers);
    }
}
