//! Recognize Django bootstrap calls and plugin declarations without counting comments.
use ruff_python_ast::visitor::{walk_expr, walk_stmt, Visitor};
use ruff_python_ast::{Expr, ModModule, Stmt};
use std::collections::BTreeSet;

pub(super) fn configures_django(module: &ModModule) -> bool {
    let mut setup = Setup::default();
    setup.visit_body(&module.body);
    setup.found
}

#[derive(Default)]
struct Setup {
    settings: BTreeSet<String>,
    django: BTreeSet<String>,
    found: bool,
}

impl<'a> Visitor<'a> for Setup {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::Import(import) => {
                for alias in &import.names {
                    if alias.name.as_str() == "django" {
                        self.django
                            .insert(alias.asname.as_ref().unwrap_or(&alias.name).to_string());
                    }
                }
            }
            Stmt::ImportFrom(import)
                if import.level == 0 && import.module.as_deref() == Some("django.conf") =>
            {
                for alias in &import.names {
                    if alias.name.as_str() == "settings" {
                        self.settings
                            .insert(alias.asname.as_ref().unwrap_or(&alias.name).to_string());
                    }
                }
            }
            _ => walk_stmt(self, stmt),
        }
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        if self.found {
            return;
        }
        match expr {
            Expr::StringLiteral(value) => {
                let text = value.value.to_str();
                self.found = text == "DJANGO_SETTINGS_MODULE"
                    || text == "pytest-django"
                    || text == "pytest_django"
                    || text.starts_with("pytest_django.");
            }
            Expr::Call(call) => {
                if let Expr::Attribute(attr) = call.func.as_ref() {
                    if let Expr::Name(name) = attr.value.as_ref() {
                        self.found = match attr.attr.as_str() {
                            "configure" => self.settings.contains(name.id.as_str()),
                            "setup" => self.django.contains(name.id.as_str()),
                            _ => false,
                        };
                    }
                }
                walk_expr(self, expr);
            }
            _ => walk_expr(self, expr),
        }
    }
}
