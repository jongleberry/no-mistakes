impl<'a> Reads<'_, 'a> {
    fn conditional(&mut self, branch: &'a ruff_python_ast::StmtIf) {
        self.visit_expr(&branch.test);
        let mut exits = None;
        let incoming = self.imports.clone();
        self.visit_body(&branch.body);
        self.branch_exit(&branch.body, &mut exits);
        self.imports = incoming;
        for clause in &branch.elif_else_clauses {
            if let Some(test) = &clause.test {
                self.visit_expr(test);
            }
            // Only effects of evaluating the conditions reach a later arm.
            let next = self.imports.clone();
            self.visit_body(&clause.body);
            self.branch_exit(&clause.body, &mut exits);
            self.imports = next;
        }
        if branch
            .elif_else_clauses
            .last()
            .is_none_or(|c| c.test.is_some())
        {
            self.collect_exit(&mut exits);
        }
        if let Some(common) = exits {
            self.imports = common;
        }
    }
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
            self.branch_exit(&case.body, &mut exits);
        }
        if !exhaustive {
            self.imports = incoming;
            self.collect_exit(&mut exits);
        }
        if let Some(common) = exits {
            self.imports = common;
        }
    }

    fn branch_exit(&mut self, body: &[Stmt], exits: &mut Option<BTreeMap<String, String>>) {
        if !body.iter().any(super::names::terminates) {
            self.collect_exit(exits);
        }
    }

    fn loop_exit(&mut self, stmt: &Stmt) {
        let mut paths = std::mem::take(&mut self.loops);
        self.collect_exit(if stmt.is_break_stmt() {
            &mut paths.breaks
        } else {
            &mut paths.normal
        });
        self.loops = paths;
    }

    fn collect_exit(&mut self, exits: &mut Option<BTreeMap<String, String>>) {
        if let Some(common) = exits {
            self.join_exit(common);
        } else {
            *exits = Some(self.imports.clone());
        }
    }

    fn with_branches(&mut self, branch: &'a ruff_python_ast::StmtWith) {
        for item in &branch.items {
            self.visit_with_item(item);
        }
        // __exit__ can suppress an exception after any prefix of the body.
        let mut exits = self.imports.clone();
        for stmt in &branch.body {
            self.join_exit(&mut exits);
            self.visit_stmt(stmt);
        }
        self.join_exit(&mut exits);
        // Suppression changes possible requests, but a successful with body
        // still supplies the imports used to recognize file reads.
        self.imports.extend(
            exits
                .into_iter()
                .filter(|(_, v)| clients::request_binding(v)),
        );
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
            if pending != self.imports {
                if self.exceptional {
                    self.imports = pending;
                } else {
                    // Only normal exits flow past finally. During the extra
                    // walk nested finalizers need just their combined input.
                    let normal = std::mem::replace(&mut self.imports, pending);
                    let deferred = self.deferred.len();
                    self.exceptional = true;
                    self.visit_body(&branch.finalbody);
                    self.exceptional = false;
                    self.deferred.truncate(deferred);
                    self.imports = normal;
                }
            }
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
        // File reads require identical imports on every path. HTTP calls
        // need every possible receiver, including one bound on just one arm.
        let alternatives = self.clients.alternatives(common, &self.imports);
        for key in ["open", "__file__"] {
            if common.get(key) != self.imports.get(key) && !common.contains_key(key) {
                common.insert(key.to_owned(), String::new());
            }
        }
        common.retain(|key, value| {
            let other = self.imports.get(key);
            if other == Some(value) || clients::possible_receiver(value) {
                return true;
            }
            value.clear();
            matches!(key.as_str(), "open" | "__file__")
        });
        for (key, value) in &self.imports {
            if clients::possible_receiver(value) {
                self.clients
                    .merge_receiver(common, key.clone(), value.clone());
            }
        }
        common.extend(alternatives);
    }
}

#[derive(Default)]
struct LoopExits {
    breaks: Option<BTreeMap<String, String>>,
    normal: Option<BTreeMap<String, String>>,
}
