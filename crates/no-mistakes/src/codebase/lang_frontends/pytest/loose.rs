//! Fixture uses that cannot be tied to one test file.
//!
//! `needs_db = pytest.mark.usefixtures("db")`, `request.getfixturevalue("db")`
//! and a test inherited from a base class each use a fixture for tests that
//! another file can hold. Their names are kept, so that the providers of those
//! names are not taken for fully traced.

use super::names::{parts, Names};
use super::reader::required;
use super::Fixtures;
use ruff_python_ast::visitor::{walk_expr, walk_stmt, Visitor};
use ruff_python_ast::{Decorator, Expr, ExprCall, ExprContext, Stmt, StmtFunctionDef};
use std::collections::BTreeSet;

pub(super) struct Loose<'r> {
    pub(super) names: &'r Names,
    /// pytest is configured to collect functions of any name.
    pub(super) renamed: bool,
    /// Offsets of the function names and mark ends whose tests are known.
    pub(super) known: &'r BTreeSet<u32>,
    pub(super) facts: &'r mut Fixtures,
}

impl<'a> Visitor<'a> for Loose<'_> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        if let Stmt::ClassDef(class) = stmt {
            self.facts.receivers.class(class, self.names);
        }
        if let Stmt::FunctionDef(function) = stmt {
            let loose = self.may_request(function);
            let offset = function.name.range.start().to_u32();
            let declared = self.names.declared(function);
            if let Some(name) = declared.as_ref().and_then(|d| d.name.as_deref()) {
                self.facts.receivers.fixture(name, function);
            }
            let pytest_parameter = declared.is_some()
                || super::receivers::setup(function)
                || matches!(self.facts.kind, super::Kind::Test(true))
                    && (self.renamed || function.name.starts_with("test"));
            if pytest_parameter {
                for arg in function
                    .parameters
                    .args
                    .iter()
                    .chain(&function.parameters.kwonlyargs)
                {
                    let name = arg.parameter.name.as_str();
                    let extension = declared.as_ref().and_then(|d| d.name.as_deref()) == Some(name);
                    if arg.default.is_none()
                        && !self.facts.module.direct_params.contains(name)
                        && !function
                            .decorator_list
                            .iter()
                            .any(|d| self.names.direct_params(&d.expression).contains(name))
                        && !self.facts.classes.iter().any(|class| {
                            class.methods.contains(&offset)
                                && (class.direct_params.contains(name)
                                    || !extension && class.definitions.contains_key(name))
                        })
                    {
                        let param = arg.parameter.name.range.start().to_u32();
                        self.facts.patch_params.insert(param);
                        if extension
                            && !self
                                .facts
                                .classes
                                .iter()
                                .any(|class| class.methods.contains(&offset))
                        {
                            self.facts.extensions.insert(param);
                        }
                    }
                }
            }
            if loose {
                self.facts.loose.extend(required(function, false));
            }
        }
        walk_stmt(self, stmt);
    }

    fn visit_decorator(&mut self, decorator: &'a Decorator) {
        let (callee, arguments) = parts(&decorator.expression);
        if !self.names.is_fixture(callee) {
            self.visit_expr(&decorator.expression);
        } else if let Some(arguments) = arguments {
            self.visit_arguments(arguments);
        }
    }

    fn visit_expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Call(call) if self.known.contains(&call.arguments.range.end().to_u32()) => return,
            Expr::Call(call) if self.names_fixtures(call) => {
                self.visit_arguments(&call.arguments);
                return;
            }
            // `pytest.fixture(make)` creates a fixture with unread parameters.
            _ if self.names.is_fixture(expr) => self.facts.any = true,
            Expr::Attribute(attribute) => {
                self.facts.any |= match attribute.attr.as_str() {
                    "usefixtures" | "getfixturevalue" => true,
                    "fixturenames" => attribute.ctx != ExprContext::Load,
                    _ => matches!(attribute.value.as_ref(),
                        Expr::Attribute(names) if names.attr.as_str() == "fixturenames"),
                };
            }
            _ => {}
        }
        walk_expr(self, expr);
    }
}

impl Loose<'_> {
    /// A decorator from elsewhere can turn a function into a fixture or a test.
    fn may_request(&self, function: &StmtFunctionDef) -> bool {
        !self.known.contains(&function.name.range.start().to_u32())
            // pytest passes a hook its own arguments, not fixtures.
            && !function.name.starts_with("pytest_")
            && (self.renamed
                || function.name.starts_with("test")
                || !self.names.all_plain(&function.decorator_list))
    }

    /// Reads the names of a `usefixtures` or `getfixturevalue` call.
    fn names_fixtures(&mut self, call: &ExprCall) -> bool {
        let Expr::Attribute(method) = call.func.as_ref() else {
            return false;
        };
        let arguments = &call.arguments;
        match method.attr.as_str() {
            "usefixtures" => arguments.args.iter().for_each(|name| self.name(Some(name))),
            "getfixturevalue" => self.name(arguments.find_argument_value("argname", 0)),
            _ => return false,
        }
        true
    }

    fn name(&mut self, name: Option<&Expr>) {
        match name {
            Some(Expr::StringLiteral(name)) => {
                self.facts.loose.insert(name.value.to_str().to_owned());
            }
            _ => self.facts.any = true,
        }
    }
}
