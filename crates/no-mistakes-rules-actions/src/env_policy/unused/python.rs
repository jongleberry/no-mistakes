use super::ScopeScan;
use ruff_python_ast::visitor::{walk_expr, Visitor};
use ruff_python_ast::{Expr, ExprContext, PySourceType};
use ruff_python_parser::parse_unchecked_source;
use std::collections::BTreeSet;

mod imports;
use imports::ImportScan;

pub(crate) fn scan_source(source: &str, scan: &mut ScopeScan) {
    let parsed = parse_unchecked_source(source, PySourceType::Python);
    if !parsed.errors().is_empty() {
        scan.hide("a tracked Python file cannot be parsed, so environment readers cannot be proven absent");
        return;
    }
    let mut imports = ImportScan::default();
    for statement in parsed.suite() {
        imports.visit_stmt(statement);
    }
    if imports.shadowed() {
        scan.hide("rebinds a Python `os` environment import or parameter, so environment readers cannot be proven");
        return;
    }
    let mut visitor = PyScan {
        scan,
        os_names: imports.os_names,
        environ_names: imports.environ_names,
        getenv_names: imports.getenv_names,
    };
    for statement in parsed.suite() {
        visitor.visit_stmt(statement);
    }
}

struct PyScan<'a> {
    scan: &'a mut ScopeScan,
    os_names: BTreeSet<String>,
    environ_names: BTreeSet<String>,
    getenv_names: BTreeSet<String>,
}

impl<'a> Visitor<'a> for PyScan<'_> {
    fn visit_expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Subscript(subscript) if self.is_unproven_os_environ(&subscript.value) => {
                self.scan.hide(
                    "uses `os.environ` without a visible `import os`, so the object cannot be proven to be Python's environment mapping",
                );
                return;
            }
            Expr::Subscript(subscript) if self.is_environ(&subscript.value) => {
                if matches!(subscript.ctx, ExprContext::Load) {
                    match subscript.slice.as_ref() {
                        Expr::StringLiteral(name) => {
                            self.scan.reader(name.value.to_str().to_string());
                        }
                        _ => self.scan.hide(
                            "uses dynamic `os.environ` subscript access, so environment readers cannot be proven absent",
                        ),
                    }
                }
                return;
            }
            Expr::Call(call) => {
                if self.scan_env_call(call) {
                    return;
                }
            }
            Expr::Attribute(_) if self.is_environ(expr) => {
                self.scan.hide(
                    "uses the whole `os.environ` mapping, so environment readers cannot be proven absent",
                );
                return;
            }
            Expr::Name(name) if self.environ_names.contains(name.id.as_str()) => {
                self.scan.hide(
                    "uses the whole `os.environ` mapping, so environment readers cannot be proven absent",
                );
                return;
            }
            _ => {}
        }
        walk_expr(self, expr);
    }
}

impl PyScan<'_> {
    fn scan_env_call(&mut self, call: &ruff_python_ast::ExprCall) -> bool {
        match call.func.as_ref() {
            Expr::Attribute(attribute) if self.is_environ(&attribute.value) => {
                if attribute.attr.id.as_str() == "get" {
                    match call.arguments.args.first() {
                        Some(Expr::StringLiteral(name)) => {
                            self.scan.reader(name.value.to_str().to_string());
                        }
                        _ => self.scan.hide(
                            "uses dynamic `os.environ.get` access, so environment readers cannot be proven absent",
                        ),
                    }
                } else {
                    self.scan.hide(
                        "uses an `os.environ` mapping method this check does not recognize, so environment readers cannot be proven absent",
                    );
                }
                self.scan_call_tail(call);
                true
            }
            Expr::Attribute(attribute) if self.is_os_getenv(attribute) => {
                self.scan_getenv(call);
                true
            }
            Expr::Name(name) if self.getenv_names.contains(name.id.as_str()) => {
                self.scan_getenv(call);
                true
            }
            _ => false,
        }
    }

    fn scan_getenv(&mut self, call: &ruff_python_ast::ExprCall) {
        match call.arguments.args.first() {
            Some(Expr::StringLiteral(name)) => {
                self.scan.reader(name.value.to_str().to_string());
            }
            _ => self.scan.hide(
                "uses dynamic `os.getenv` access, so environment readers cannot be proven absent",
            ),
        }
        self.scan_call_tail(call);
    }

    fn scan_call_tail(&mut self, call: &ruff_python_ast::ExprCall) {
        for argument in call.arguments.args.iter().skip(1) {
            self.visit_expr(argument);
        }
        for keyword in &call.arguments.keywords {
            self.visit_expr(&keyword.value);
        }
    }

    fn is_unproven_os_environ(&self, expr: &Expr) -> bool {
        let Expr::Attribute(attribute) = expr else {
            return false;
        };
        attribute.attr.id.as_str() == "environ"
            && matches!(attribute.value.as_ref(), Expr::Name(name) if name.id.as_str() == "os")
            && !self.is_os_name("os")
    }

    fn is_environ(&self, expr: &Expr) -> bool {
        match expr {
            Expr::Name(name) => self.environ_names.contains(name.id.as_str()),
            Expr::Attribute(attribute) => {
                attribute.attr.id.as_str() == "environ"
                    && matches!(attribute.value.as_ref(), Expr::Name(name) if self.is_os_name(name.id.as_str()))
            }
            _ => false,
        }
    }

    fn is_os_getenv(&self, attribute: &ruff_python_ast::ExprAttribute) -> bool {
        attribute.attr.id.as_str() == "getenv"
            && matches!(attribute.value.as_ref(), Expr::Name(name) if self.is_os_name(name.id.as_str()))
    }

    fn is_os_name(&self, name: &str) -> bool {
        self.os_names.contains(name)
    }
}
