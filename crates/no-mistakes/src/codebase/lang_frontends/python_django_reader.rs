impl Reader<'_> {
    fn django_assignment(&mut self, stmt: &Stmt) {
        if self.scopes.len() != 1 {
            return;
        }
        let value = match stmt {
            Stmt::Assign(a) if a.targets.iter().any(installed_apps) => &a.value,
            Stmt::AnnAssign(a) if installed_apps(&a.target) => {
                let Some(value) = &a.value else { return };
                value
            }
            _ => return,
        };
        self.file.django.record_apps(value);
    }

    fn django_call(&mut self, api: &str, call: &ruff_python_ast::ExprCall) {
        let facts = &mut self.file.django;
        match api {
            "django.core.management.call_command" => {
                let args = &call.arguments;
                let command = args
                    .args
                    .first()
                    .or_else(|| args.find_keyword("command_name").map(|kw| &kw.value));
                if let Some(Expr::StringLiteral(name)) = command {
                    facts.commands.insert(name.value.to_str().to_owned());
                } else {
                    facts.unknown_command = true;
                }
            }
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
            _ => {}
        }
    }
}

fn installed_apps(expr: &Expr) -> bool {
    matches!(expr, Expr::Name(name) if name.id == "INSTALLED_APPS")
}
