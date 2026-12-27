use ruff_python_ast::statement_visitor::{walk_stmt, StatementVisitor};
use ruff_python_ast::{Expr, Stmt, StmtClassDef};
use std::collections::BTreeSet;

/// A later class can bring a mixin's runTest into a TestCase. Collect base
/// names before deciding which class bodies need possible-case scope.
#[derive(Default)]
pub(super) struct Mixins(BTreeSet<String>);

impl Mixins {
    pub(super) fn read(body: &[Stmt]) -> Self {
        let mut mixins = Self::default();
        mixins.visit_body(body);
        mixins
    }

    pub(super) fn scope(&self, class: &StmtClassDef) -> Scope {
        if !class.bases().is_empty()
            || !class.decorator_list.is_empty()
            // Unpacking can supply a metaclass too.
            || !class.keywords().is_empty()
            || self.0.contains(class.name.as_str())
        {
            Scope::PossibleCase
        } else {
            Scope::Ordinary
        }
    }

    fn record(&mut self, base: &Expr) {
        let name = match base {
            Expr::Name(name) => name.id.as_str(),
            Expr::Attribute(attr) => attr.attr.as_str(),
            Expr::Subscript(sub) => return self.record(&sub.value),
            _ => return,
        };
        self.0.insert(name.to_owned());
    }
}

impl<'a> StatementVisitor<'a> for Mixins {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        if let Stmt::ClassDef(class) = stmt {
            for base in class.bases() {
                self.record(base);
            }
        }
        if !matches!(stmt, Stmt::FunctionDef(_)) {
            walk_stmt(self, stmt);
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(super) enum Scope {
    #[default]
    Ordinary,
    PossibleCase,
}

impl Scope {
    pub(super) fn is_test_name(self, name: &str) -> bool {
        name.starts_with("test")
            || name.starts_with("Test")
            || name == "load_tests"
            || (matches!(self, Self::PossibleCase) && name == "runTest")
    }
}

/// A project base can supply runTest to a case in another module.
pub(super) fn is_test_name(name: &str) -> bool {
    Scope::PossibleCase.is_test_name(name)
}
