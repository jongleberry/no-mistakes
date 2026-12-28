// Keep attribute bindings in the same scope and branch joins as imports.
pub(super) fn binding(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Name(n) => Some(n.id.to_string()),
        Expr::Attribute(a) if matches!(a.value.as_ref(), Expr::Name(n) if n.id.as_str() == "self") => {
            Some(format!("self.{}", a.attr))
        }
        _ => None,
    }
}

impl<'a> Reads<'_, 'a> {
    pub(super) fn assignment(&mut self, stmt: &'a Stmt) {
        let (value, targets) = match stmt {
            Stmt::Assign(a) => (a.value.as_ref(), a.targets.as_slice()),
            Stmt::AnnAssign(a) => {
                let Some(value) = a.value.as_deref() else {
                    // Annotation alone declares a function local but preserves a module binding.
                    if !self.function_scope && matches!(a.target.as_ref(), Expr::Name(_)) {
                        self.visit_annotation(&a.annotation);
                    } else {
                        walk_stmt(self, stmt);
                    }
                    return;
                };
                (value, std::slice::from_ref(a.target.as_ref()))
            }
            _ => unreachable!(),
        };
        let factory = self.factory(value).or_else(|| {
            if let Some(computed) = self.computed(value) {
                return Some(self.clients.store(computed));
            }
            match value {
                Expr::FString(_) => Some(self.clients.store(self.operand(value))),
                Expr::StringLiteral(s) => Some(format!("{}{}", formats::TEXT, s.value.to_str())),
                Expr::Call(_) => Some(HELPER.into()),
                Expr::Name(_) | Expr::Attribute(_) => binding(value)
                    .and_then(|key| self.imports.get(&key).cloned())
                    .filter(|kind| {
                        possible_receiver(kind) || formats::is_value(kind) || kind.contains('.')
                    })
                    .or_else(|| match value {
                        Expr::Attribute(_) => Some(self.clients.store(self.operand(value))),
                        _ => None,
                    }),
                _ => None,
            }
        });
        walk_stmt(self, stmt);
        self.bind_client(factory, targets);
    }

    pub(super) fn bind_client(&mut self, factory: Option<String>, targets: &[Expr]) {
        for key in targets.iter().filter_map(binding) {
            if let Some(kind) = &factory {
                self.imports.insert(key, kind.clone());
            } else if key.starts_with("self.") {
                self.imports.insert(key, "<instance override>".into());
            }
        }
    }
}

impl<'a> Reads<'_, 'a> {
    pub(super) fn bind_from_import(&mut self, import: &ruff_python_ast::StmtImportFrom) {
        let module = if import.level == 0 {
            import.module.as_ref().map(|m| m.as_str())
        } else {
            self.scope
                .and_then(|s| s.relative_modules.get(&import.start().to_u32()))
                .map(String::as_str)
        };
        for alias in &import.names {
            let local = alias.asname.as_ref().unwrap_or(&alias.name);
            let target = module.map_or_else(
                || "<relative import>".into(),
                |m| format!("{m}.{}", alias.name),
            );
            self.imports.insert(local.to_string(), target);
        }
    }

    pub(super) fn augment(&mut self, stmt: &'a Stmt, a: &ruff_python_ast::StmtAugAssign) {
        let value = (a.op == ruff_python_ast::Operator::Add).then(|| {
            let join = formats::Value::Join(
                Box::new(self.operand(&a.target)),
                Box::new(self.operand(&a.value)),
            );
            self.clients.store(join)
        });
        walk_stmt(self, stmt);
        self.bind_client(value, std::slice::from_ref(a.target.as_ref()));
    }

    pub(super) fn loop_bindings(&mut self, stmt: &'a Stmt) {
        use super::super::names::{may_repeat, populated_iterable};

        let (runs, repeats, target, body, otherwise) = match stmt {
            Stmt::For(branch) => {
                self.visit_expr(&branch.iter);
                (
                    populated_iterable(&branch.iter),
                    may_repeat(&branch.iter),
                    Some(&branch.target),
                    &branch.body,
                    &branch.orelse,
                )
            }
            Stmt::While(branch) => {
                let runs = match branch.test.as_ref() {
                    Expr::BooleanLiteral(flag) => Some(flag.value),
                    _ => None,
                };
                (runs, true, None, &branch.body, &branch.orelse)
            }
            _ => unreachable!(),
        };
        // A later test or body read can see a write from any earlier
        // iteration, including one ending in continue. Keep the first value
        // alongside uncertainty so derived URLs carry both through exits.
        let mut carried = Vec::new();
        if repeats && runs != Some(false) {
            let mut writes = Writes::default();
            writes.visit_body(body);
            for key in writes.0 {
                if let Some(value) = self.imports.get_mut(&key).filter(|s| formats::is_value(s)) {
                    let arms = BTreeSet::from([Some(value.clone()), None]);
                    let widened = self.clients.store(formats::Value::Choices(arms));
                    let original = std::mem::replace(value, widened.clone());
                    carried.push((key, widened, original));
                }
            }
        }
        if let Stmt::While(branch) = stmt {
            self.visit_expr(&branch.test);
        }
        if runs == Some(false) {
            self.visit_body(otherwise);
            return;
        }
        let outer = std::mem::take(&mut self.loops);
        let mut skipped = runs.is_none().then(|| self.imports.clone());
        if let Some(target) = target {
            self.visit_expr(target);
        }
        self.visit_body(body);
        let mut paths = std::mem::replace(&mut self.loops, outer);
        self.branch_exit(body, &mut paths.normal);
        // The skipped path never sees body writes. If every continuing
        // path also kept the exact entry binding, only a break could have
        // changed it, so remove this loop's uncertainty before else.
        for (key, widened, original) in carried {
            for state in skipped.iter_mut().chain(&mut paths.normal) {
                if let Some(value) = state.get_mut(&key).filter(|v| **v == widened) {
                    value.clone_from(&original);
                }
            }
        }
        if let Some(entry) = skipped {
            self.imports = entry;
            self.collect_exit(&mut paths.normal);
        }
        // A break bypasses else but can still supply a client after the loop.
        if let Some(normal) = paths.normal.filter(|_| target.is_some() || runs.is_none()) {
            self.imports = normal;
            self.visit_body(otherwise);
            if let Some(ref mut breaks) = paths.breaks {
                self.join_exit(breaks);
            }
        }
        if let Some(exits) = paths.breaks {
            self.imports = exits;
        }
    }
}

#[derive(Default)]
struct Writes(BTreeSet<String>);

impl<'a> Visitor<'a> for Writes {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        if !matches!(stmt, Stmt::FunctionDef(_) | Stmt::ClassDef(_)) {
            walk_stmt(self, stmt);
        }
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        use ruff_python_ast::ExprContext::Load;
        if matches!(expr, Expr::Name(n) if n.ctx != Load)
            || matches!(expr, Expr::Attribute(a) if a.ctx != Load)
        {
            if let Some(key) = binding(expr) {
                self.0.insert(key);
            }
        }
        ruff_python_ast::visitor::walk_expr(self, expr);
    }
}
