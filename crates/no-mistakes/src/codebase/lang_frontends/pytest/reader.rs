//! Reads the fixtures of one parsed file and the tests that ask for them.

use super::loose::Loose;
use super::names::Names;
use super::shared::Shared;
use super::{Fixtures, Kind, Scope};
use ruff_python_ast::visitor::Visitor;
use ruff_python_ast::{Decorator, Expr, ModModule, Stmt, StmtClassDef, StmtFunctionDef};
use std::collections::BTreeSet;

pub(super) struct Reader {
    pub(super) names: Names,
    /// Function name starts and the ends of marks and literal `getfixturevalue`
    /// calls already accounted for by the reader.
    known: BTreeSet<u32>,
    pub(super) facts: Fixtures,
}

impl Reader {
    pub(super) fn read(module: &ModModule, kind: Kind, renamed: bool) -> Fixtures {
        let mut reader = Self {
            names: Names::read(&module.body),
            known: BTreeSet::new(),
            facts: Fixtures {
                kind,
                ..Default::default()
            },
        };
        let mut scope = Scope::default();
        for stmt in &module.body {
            reader.facts.receivers.factory(stmt);
            match (kind, stmt) {
                (Kind::Conftest, _) => reader.provider(stmt, false, &mut scope),
                (_, Stmt::ClassDef(class)) if is_test_class(class) => reader.class(class),
                _ => reader.member(stmt, false, &mut scope),
            }
        }
        let Self {
            names,
            mut known,
            mut facts,
        } = reader;
        facts.module = scope;
        facts.open |= names.star;
        if matches!(kind, Kind::Test(true)) {
            super::parameters::lookups(&module.body, &names, &mut known, &mut facts.loose);
        }
        Loose {
            names: &names,
            renamed: renamed && kind != Kind::Conftest,
            known: &known,
            facts: &mut facts,
        }
        .visit_body(&module.body);
        if kind != Kind::Conftest {
            Shared::read(&names, &module.body, &mut facts);
        }
        facts.imported = names.imported;
        facts
    }

    fn class(&mut self, class: &StmtClassDef) {
        let mut scope = Scope {
            direct_params: expressions(&class.decorator_list)
                .flat_map(|mark| self.names.direct_params(mark))
                .collect(),
            ..Default::default()
        };
        self.marks(expressions(&class.decorator_list), &mut scope);
        for stmt in &class.body {
            self.member(stmt, true, &mut scope);
            if let Stmt::FunctionDef(method) = stmt {
                scope.methods.insert(method.name.range.start().to_u32());
            }
        }
        self.facts.classes.push(scope);
    }

    /// Reads a function or a `pytestmark` of a test module or class.
    fn member(&mut self, stmt: &Stmt, method: bool, scope: &mut Scope) {
        let (target, value) = match stmt {
            Stmt::FunctionDef(function) => {
                self.function(function, method, scope);
                if function.name.starts_with("test") && self.names.declared(function).is_none() {
                    self.known.insert(function.name.range.start().to_u32());
                    scope.requests.extend(required(function, method));
                    self.marks(expressions(&function.decorator_list), scope);
                }
                return;
            }
            Stmt::Assign(assign) => (assign.targets.first(), Some(&*assign.value)),
            Stmt::AnnAssign(assign) => (Some(&*assign.target), assign.value.as_deref()),
            _ => return,
        };
        if matches!(target, Some(Expr::Name(name)) if name.id.as_str() == "pytestmark") {
            if let Some(expr) = value {
                scope.direct_params.extend(self.names.direct_params(expr));
            }
            match value {
                Some(Expr::List(marks)) => self.marks(marks.elts.iter(), scope),
                Some(Expr::Tuple(marks)) => self.marks(marks.elts.iter(), scope),
                value => self.marks(value.into_iter(), scope),
            }
        }
    }

    /// Records a `@pytest.fixture` with its literal options.
    pub(super) fn function(&mut self, function: &StmtFunctionDef, method: bool, scope: &mut Scope) {
        let Some(declared) = self.names.declared(function) else {
            // A `conftest.py` cannot import a method.
            let undeclared = match self.names.may_declare(function) {
                _ if method => return,
                None => return,
                Some(true) => &mut self.facts.renamed,
                Some(false) => &mut self.facts.decorated,
            };
            undeclared.insert(function.name.to_string());
            return;
        };
        if declared.name.as_deref() != Some(function.name.as_str()) {
            self.facts.renamed.insert(function.name.to_string());
        }
        let Some(name) = declared.name else {
            scope.dynamic_name = true;
            return;
        };
        if !method {
            self.facts.receivers.fixture(&name, function);
        }
        match declared.autouse {
            Some(true) => {
                scope.autouse.insert(name.clone());
            }
            Some(false) => {}
            // Any test below can use it.
            None => {
                self.facts.loose.insert(name.clone());
            }
        }
        self.known.insert(function.name.range.start().to_u32());
        scope.definitions.insert(name, required(function, method));
    }

    /// Records the fixtures that `usefixtures` marks name for `scope`.
    fn marks<'e>(&mut self, marks: impl Iterator<Item = &'e Expr>, scope: &mut Scope) {
        for call in marks.filter_map(|mark| self.names.mark(".usefixtures", mark)) {
            let names = call.arguments.args.iter().map(|name| match name {
                Expr::StringLiteral(name) => Some(name.value.to_str().to_owned()),
                _ => None,
            });
            if let Some(names) = names.collect::<Option<Vec<_>>>() {
                scope.requests.extend(names);
                self.known.insert(call.arguments.range.end().to_u32());
            }
        }
    }
}

fn expressions(decorators: &[Decorator]) -> impl Iterator<Item = &Expr> {
    decorators.iter().map(|decorator| &decorator.expression)
}

/// pytest collects `Test*` classes, and `unittest` cases of any name.
fn is_test_class(class: &StmtClassDef) -> bool {
    class.name.starts_with("Test")
        || class.bases().iter().any(|base| match base {
            Expr::Name(name) => name.id.ends_with("TestCase"),
            Expr::Attribute(attribute) => attribute.attr.ends_with("TestCase"),
            _ => false,
        })
}

/// Parameters without a default, which pytest fills from fixtures.
pub(super) fn required(function: &StmtFunctionDef, method: bool) -> Vec<String> {
    let params = &function.parameters;
    params
        .args
        .iter()
        .skip(usize::from(method))
        .chain(&params.kwonlyargs)
        .filter(|param| param.default.is_none())
        .map(|param| param.parameter.name.to_string())
        .collect()
}
