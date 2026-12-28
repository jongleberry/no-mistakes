// Keep attribute bindings in the same scope and branch joins as imports.
fn binding(expr: &Expr) -> Option<String> {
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
        let factory = self.factory(value).or_else(|| match value {
            Expr::StringLiteral(s) => Some(format!("{}{}", formats::TEXT, s.value.to_str())),
            Expr::Call(_) => Some("<helper>".into()),
            Expr::Name(_) | Expr::Attribute(_) => binding(value)
                .and_then(|key| self.imports.get(&key).cloned())
                .filter(|kind| kind.starts_with(CLIENT) || kind == "requests" || kind == "httpx"),
            _ => None,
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
