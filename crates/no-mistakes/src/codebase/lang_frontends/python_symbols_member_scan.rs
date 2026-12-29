#[derive(Default)]
struct NamedWriteScan {
    names: BTreeSet<String>,
}

impl<'a> Visitor<'a> for NamedWriteScan {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::FunctionDef(function) => {
                for decorator in &function.decorator_list {
                    self.visit_expr(&decorator.expression);
                }
                if let Some(type_params) = &function.type_params {
                    self.visit_type_params(type_params);
                }
                for parameter in function.parameters.iter_non_variadic_params() {
                    if let Some(default) = parameter.default() {
                        self.visit_expr(default);
                    }
                    if let Some(annotation) = parameter.annotation() {
                        self.visit_expr(annotation);
                    }
                }
                for parameter in [&function.parameters.vararg, &function.parameters.kwarg]
                    .into_iter()
                    .flatten()
                {
                    if let Some(annotation) = parameter.annotation() {
                        self.visit_expr(annotation);
                    }
                }
                if let Some(returns) = &function.returns {
                    self.visit_expr(returns);
                }
            }
            Stmt::ClassDef(class) => {
                for decorator in &class.decorator_list {
                    self.visit_expr(&decorator.expression);
                }
                if let Some(type_params) = &class.type_params {
                    self.visit_type_params(type_params);
                }
                if let Some(arguments) = &class.arguments {
                    for argument in &arguments.args {
                        self.visit_expr(argument);
                    }
                    for keyword in &arguments.keywords {
                        self.visit_expr(&keyword.value);
                    }
                }
            }
            _ => walk_stmt(self, stmt),
        }
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Named(named) => {
                if let Expr::Name(name) = named.target.as_ref() {
                    self.names.insert(name.id.to_string());
                }
                walk_expr(self, expr);
            }
            Expr::Lambda(_) => {}
            _ => walk_expr(self, expr),
        }
    }
}

fn collect_self_attribute_writes(info: &mut PythonClass, method: &StmtFunctionDef) {
    if method
        .decorator_list
        .iter()
        .any(|decorator| dotted(&decorator.expression).is_some_and(|name| name == "staticmethod"))
    {
        return;
    }
    let Some(parameter) = method
        .parameters
        .posonlyargs
        .iter()
        .chain(&method.parameters.args)
        .next()
    else {
        return;
    };
    let mut scan = SelfAttributeWriteScan {
        receiver: parameter.parameter.name.as_str(),
        members: BTreeSet::new(),
    };
    for stmt in &method.body {
        scan.visit_stmt(stmt);
    }
    info.unknown_methods.extend(scan.members);
}

struct SelfAttributeWriteScan<'a> {
    receiver: &'a str,
    members: BTreeSet<String>,
}

impl<'a> Visitor<'a> for SelfAttributeWriteScan<'_> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::Assign(assign) => self.mark_targets(&assign.targets),
            Stmt::AnnAssign(assign) => self.mark_target(&assign.target),
            Stmt::AugAssign(assign) => self.mark_target(&assign.target),
            Stmt::Delete(delete) => self.mark_targets(&delete.targets),
            _ => {}
        }
        walk_stmt(self, stmt);
    }
}

impl SelfAttributeWriteScan<'_> {
    fn mark_targets(&mut self, targets: &[Expr]) {
        for target in targets {
            self.mark_target(target);
        }
    }

    fn mark_target(&mut self, target: &Expr) {
        match target {
            Expr::Attribute(attr)
                if matches!(
                    attr.value.as_ref(),
                    Expr::Name(name) if name.id.as_str() == self.receiver
                ) =>
            {
                self.members.insert(attr.attr.to_string());
            }
            Expr::Tuple(tuple) => self.mark_targets(&tuple.elts),
            Expr::List(list) => self.mark_targets(&list.elts),
            Expr::Starred(star) => self.mark_target(&star.value),
            _ => {}
        }
    }
}
