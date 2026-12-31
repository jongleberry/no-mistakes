use super::super::django::app_items;

impl Reader<'_> {
    fn django_assignment(&mut self, stmt: &Stmt) {
        if self.scopes.len() != 1 {
            return;
        }
        if let Stmt::ClassDef(class) = stmt {
            if class
                .bases()
                .iter()
                .any(|base| self.qualified(base).as_deref() == Some("django.apps.AppConfig"))
            {
                if let Some(name) = app_config_name(&class.body) {
                    self.file
                        .django
                        .configs
                        .insert(class.name.to_string(), name.to_owned());
                }
            }
            return;
        }
        let value = match stmt {
            Stmt::AugAssign(a) if installed_apps(&a.target) => {
                let items = app_items(&a.value).filter(|_| a.op == ruff_python_ast::Operator::Add);
                self.file.django.add_apps(items);
                return;
            }
            Stmt::Assign(a) if a.targets.iter().any(installed_apps) => &a.value,
            Stmt::AnnAssign(a) if installed_apps(&a.target) => {
                let Some(value) = &a.value else { return };
                value
            }
            _ => return,
        };
        self.file.django.record_apps(value);
    }

    fn django_app_addition(&mut self, call: &ruff_python_ast::ExprCall) {
        let Expr::Attribute(method) = call.func.as_ref() else {
            return;
        };
        if self.scopes.len() != 1 || !installed_apps(&method.value) {
            return;
        }
        let args = &call.arguments;
        let items = match (method.attr.as_str(), args.args.as_ref()) {
            ("append", [item]) | ("insert", [_, item]) => Some(std::slice::from_ref(item)),
            ("extend", [items]) => app_items(items),
            ("append" | "extend" | "insert", _) => None,
            _ => return,
        };
        self.file
            .django
            .add_apps(items.filter(|_| args.keywords.is_empty()));
    }

    fn django_star_call(&mut self, call: &ruff_python_ast::ExprCall) {
        let Expr::Name(name) = call.func.as_ref() else {
            return;
        };
        let local = name.id.as_str();
        if local == "call_command"
            && !self.file.stars.is_empty()
            && self.patch_binding(local).1 == 0
            && !self
                .scopes
                .iter()
                .any(|scope| scope.global_writes.contains_key(local))
        {
            self.django_call(local, call);
        }
    }

    fn django_call(&mut self, api: &str, call: &ruff_python_ast::ExprCall) {
        let facts = &mut self.file.django;
        match api {
            "django.conf.settings.configure" => {
                facts.configured = true;
                for kw in &call.arguments.keywords {
                    if kw
                        .arg
                        .as_ref()
                        .is_some_and(|name| name.as_str() == "INSTALLED_APPS")
                    {
                        facts.record_apps(&kw.value);
                    }
                }
            }
            "django.test.runner.DiscoverRunner" | "django.test.utils.get_runner" => {
                facts.runner = true;
            }
            _ if api.contains('.') || api == "call_command" => {
                let args = &call.arguments;
                let command = args
                    .args
                    .first()
                    .or_else(|| args.find_keyword("command_name").map(|kw| &kw.value));
                let name = match command {
                    Some(Expr::StringLiteral(name)) => Some(name.value.to_str().to_owned()),
                    _ => None,
                };
                facts.candidates.insert((api.to_owned(), name));
            }
            _ => {}
        }
    }
}

fn installed_apps(expr: &Expr) -> bool {
    matches!(expr, Expr::Name(name) if name.id == "INSTALLED_APPS")
}

fn app_config_name(body: &[Stmt]) -> Option<&str> {
    let value = body.iter().rev().find_map(|stmt| {
        let is_name = |target: &Expr| matches!(target, Expr::Name(n) if n.id == "name");
        match stmt {
            Stmt::Assign(a) if a.targets.iter().any(is_name) => Some(&a.value),
            Stmt::AnnAssign(a) if is_name(&a.target) => a.value.as_ref(),
            _ => None,
        }
    })?;
    let Expr::StringLiteral(name) = value.as_ref() else {
        return None;
    };
    Some(name.value.to_str())
}
