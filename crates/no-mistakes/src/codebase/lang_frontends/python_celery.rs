// Retain one site per source offset, even when the binding walk replays a body.
impl Reader<'_> {
    fn enqueue(&mut self, call: &ruff_python_ast::ExprCall) {
        let Expr::Attribute(attr) = call.func.as_ref() else {
            return;
        };
        if !matches!(attr.attr.as_str(), "delay" | "apply_async") {
            return;
        }
        let mut receiver = attr.value.as_ref();
        let mut parts = Vec::new();
        while let Expr::Attribute(part) = receiver {
            parts.push(part.attr.as_str());
            receiver = &part.value;
        }
        let Expr::Name(receiver) = receiver else {
            return;
        };
        let local = receiver.id.as_str();
        let mut job = self
            .lookup_binding(local)
            .0
            .cloned()
            .unwrap_or_else(|| local.to_owned());
        for part in parts.into_iter().rev() {
            job.push('.');
            job.push_str(part);
        }
        let offset = call.start().to_usize();
        let line = self.file.newlines.partition_point(|end| *end < offset) + 1;
        self.file.enqueues.insert(offset, (job, line));
    }

    fn worker(&mut self, function: &ruff_python_ast::StmtFunctionDef) {
        for decorator in &function.decorator_list {
            let (target, name) = match &decorator.expression {
                Expr::Call(call) => {
                    let name = call.arguments.find_keyword("name").and_then(|keyword| {
                        keyword
                            .value
                            .as_string_literal_expr()
                            .map(|value| value.value.to_str())
                    });
                    (call.func.as_ref(), name)
                }
                target => (target, None),
            };
            if !matches!(target, Expr::Name(n) if n.id == "shared_task")
                && !matches!(target, Expr::Attribute(a) if matches!(a.attr.as_str(), "task" | "shared_task"))
            {
                continue;
            }
            let offset = function.name.start().to_usize();
            let line = self.file.newlines.partition_point(|end| *end < offset) + 1;
            let local = function.name.to_string();
            let job = name.map(str::to_owned).unwrap_or_else(|| {
                self.root
                    .and_then(|root| super::super::super::facts::module_from_path(root, self.path))
                    .map_or_else(|| local.clone(), |module| format!("{module}.{local}"))
            });
            // A class method registers a task but does not bind a module name.
            if self.scopes.len() == 1 {
                self.file.task_names.insert(local, job.clone());
            }
            self.file.workers.insert(offset, (job, line));
            break;
        }
    }
}
