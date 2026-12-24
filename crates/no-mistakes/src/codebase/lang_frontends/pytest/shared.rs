//! Fixtures that a `conftest.py` can import from another module.

use super::conftest::runs;
use super::names::Names;
use super::resolve::{is_test_file, Files};
use super::{Fixtures, Kind};
use ruff_python_ast::statement_visitor::{walk_stmt, StatementVisitor};
use ruff_python_ast::{Expr, Stmt};
use std::collections::BTreeSet;

/// Reads the fixtures of a module that are not plain definitions: one under an
/// `if`, and one that a function creates, as in `reset = make_reset()`.
pub(super) struct Shared<'r> {
    names: &'r Names,
    in_function: bool,
    in_block: bool,
    facts: &'r mut Fixtures,
}

impl<'r> Shared<'r> {
    pub(super) fn read(names: &'r Names, body: &[Stmt], facts: &'r mut Fixtures) {
        let mut shared = Self {
            names,
            in_function: false,
            in_block: false,
            facts,
        };
        shared.visit_body(body);
    }

    /// Keeps the names that `target = value` can bind to a created fixture.
    fn binds(&mut self, target: &Expr, value: &Expr) {
        match target {
            _ if self.in_function || !runs(self.names, value) => {}
            Expr::Name(name) => {
                self.facts.computed.insert(name.id.to_string());
            }
            Expr::Tuple(tuple) => tuple.elts.iter().for_each(|name| self.binds(name, value)),
            _ => {}
        }
    }
}

impl<'a> StatementVisitor<'a> for Shared<'_> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        let outer = (self.in_function, self.in_block);
        match stmt {
            Stmt::FunctionDef(function) => {
                let is_fixture = self.names.declared(function).is_some()
                    || self.names.may_declare(function) == Some(true);
                if is_fixture && (self.in_function || self.in_block) {
                    self.facts.factory |= self.in_function;
                    self.facts.renamed.insert(function.name.to_string());
                }
                self.in_function = true;
            }
            // A method is no fixture of the module.
            Stmt::ClassDef(_) => return,
            Stmt::Assign(assign) => {
                for target in &assign.targets {
                    self.binds(target, &assign.value);
                }
            }
            Stmt::AnnAssign(assign) => {
                if let Some(value) = &assign.value {
                    self.binds(&assign.target, value);
                }
            }
            _ => self.in_block = true,
        }
        walk_stmt(self, stmt);
        (self.in_function, self.in_block) = outer;
    }
}

/// Fixtures that a `conftest.py` can import. A test file shares only its
/// automatic ones: its other names are often those of ordinary project code.
/// The result of a call counts once some module creates fixtures in a function.
pub(super) fn defined_elsewhere(files: &Files) -> BTreeSet<&str> {
    let factories = files.values().any(|file| file.factory);
    let mut names = BTreeSet::new();
    for (path, file) in files.iter().filter(|(_, file)| file.kind != Kind::Conftest) {
        names.extend(file.module.autouse.iter().map(String::as_str));
        if !is_test_file(path) {
            let defined = file.module.definitions.keys().chain(&file.renamed);
            names.extend(defined.chain(&file.decorated).map(String::as_str));
            if factories {
                names.extend(file.computed.iter().map(String::as_str));
            }
        }
    }
    names
}
