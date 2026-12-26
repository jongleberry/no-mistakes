//! What the imported names of a Python file mean to pytest.

use ruff_python_ast::statement_visitor::{walk_stmt, StatementVisitor};
use ruff_python_ast::{Arguments, Decorator, Expr, ExprCall, Stmt, StmtFunctionDef};
use std::collections::{BTreeMap, BTreeSet};

/// Modules whose functions neither create a fixture nor run project code.
const PLAIN_MODULES: [&str; 10] = [
    "contextlib",
    "dataclasses",
    "datetime",
    "functools",
    "logging",
    "os",
    "pathlib",
    "re",
    "typing",
    "unittest",
];

/// Built-in decorators that leave a function a plain function.
const PLAIN_DECORATORS: [&str; 3] = ["classmethod", "property", "staticmethod"];

#[derive(Default)]
pub(crate) struct Names {
    /// `pytest.fixture` and `fixture`, as this file spells them.
    fixture: BTreeSet<String>,
    /// `pytest.mark` and `mark`.
    mark: BTreeSet<String>,
    plain: BTreeSet<String>,
    /// Other imported names, with the name each has in its module.
    pub(super) imported: BTreeMap<String, String>,
    pub(super) star: bool,
}

/// The options of a `@pytest.fixture`. `None` is an option that is not literal.
pub(super) struct Declared {
    pub(super) name: Option<String>,
    pub(super) autouse: Option<bool>,
}

impl<'a> StatementVisitor<'a> for Names {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        match stmt {
            Stmt::Import(import) => {
                for alias in &import.names {
                    let module = alias.name.as_str();
                    let top = module.split('.').next().unwrap_or(module);
                    let local = alias.asname.as_ref().map_or(top, |name| name.as_str());
                    if module == "pytest" {
                        self.fixture.insert(format!("{local}.fixture"));
                        self.mark.insert(format!("{local}.mark"));
                    } else if PLAIN_MODULES.contains(&top) {
                        self.plain.insert(local.to_owned());
                    }
                }
            }
            Stmt::ImportFrom(import) => {
                let module = import.module.as_deref().filter(|_| import.level == 0);
                let top = module.and_then(|module| module.split('.').next());
                for alias in &import.names {
                    let name = alias.name.to_string();
                    let local = alias.asname.as_ref().unwrap_or(&alias.name).to_string();
                    match (module, name.as_str()) {
                        (Some("pytest"), "fixture") => {
                            self.fixture.insert(local);
                        }
                        (Some("pytest"), "mark") => {
                            self.mark.insert(local);
                        }
                        _ if top.is_some_and(|top| PLAIN_MODULES.contains(&top)) => {
                            self.plain.insert(local);
                        }
                        (_, "*") => self.star = true,
                        _ => {
                            self.imported.insert(local, name);
                        }
                    }
                }
            }
            // An import inside a function binds nothing at module level.
            Stmt::FunctionDef(_) | Stmt::ClassDef(_) => {}
            _ => walk_stmt(self, stmt),
        }
    }
}

impl Names {
    pub(crate) fn read(body: &[Stmt]) -> Self {
        let mut names = Self::default();
        names.visit_body(body);
        names
    }

    pub(super) fn is_fixture(&self, expr: &Expr) -> bool {
        dotted(expr).is_some_and(|name| self.fixture.contains(&name))
    }

    pub(crate) fn has_fixture(&self, function: &StmtFunctionDef) -> bool {
        self.declared(function).is_some()
    }

    pub(super) fn declared(&self, function: &StmtFunctionDef) -> Option<Declared> {
        function.decorator_list.iter().find_map(|decorator| {
            let (callee, arguments) = parts(&decorator.expression);
            self.is_fixture(callee)
                .then(|| declared(function, arguments))
        })
    }

    /// Whether a decorator from elsewhere can make `function` a fixture, and
    /// whether it is named like one, as a re-exported `pytest.fixture` is.
    pub(super) fn may_declare(&self, function: &StmtFunctionDef) -> Option<bool> {
        if function.name.starts_with("test") {
            return None;
        }
        let decorators = function.decorator_list.iter().map(|it| &it.expression);
        let unknown = decorators.filter(|expr| !self.is_plain(expr));
        let names = unknown.map(|expr| dotted(parts(expr).0).unwrap_or_default());
        let is_mark = |name: &String| {
            let owner = name.rsplit_once('.').map(|(owner, _)| owner);
            owner.is_some_and(|owner| self.mark.contains(owner))
        };
        let names = names.filter(|name| !is_mark(name));
        names.map(|name| name.contains("fixture")).max()
    }

    /// The call when `expr` is `pytest.mark.usefixtures(...)`.
    pub(super) fn usefixtures<'e>(&self, expr: &'e Expr) -> Option<&'e ExprCall> {
        let Expr::Call(call) = expr else {
            return None;
        };
        let callee = dotted(&call.func)?;
        let mark = callee.strip_suffix(".usefixtures")?;
        self.mark.contains(mark).then_some(call)
    }

    pub(super) fn all_plain(&self, decorators: &[Decorator]) -> bool {
        decorators
            .iter()
            .all(|decorator| self.is_plain(&decorator.expression))
    }

    /// Whether `expr` starts at a name of a plain module, as in `Path(x).parent`.
    pub(super) fn is_plain(&self, expr: &Expr) -> bool {
        match expr {
            Expr::Name(name) => {
                let name = name.id.as_str();
                self.plain.contains(name) || PLAIN_DECORATORS.contains(&name)
            }
            Expr::Attribute(attribute) => self.is_plain(&attribute.value),
            Expr::Subscript(subscript) => self.is_plain(&subscript.value),
            Expr::Call(call) => self.is_plain(&call.func),
            _ => false,
        }
    }
}

/// Unpacked options can rename a fixture, which changes what it shadows.
fn declared(function: &StmtFunctionDef, arguments: Option<&Arguments>) -> Declared {
    let unpacked =
        arguments.is_some_and(|arguments| arguments.keywords.iter().any(|kw| kw.arg.is_none()));
    if unpacked {
        return Declared {
            name: None,
            autouse: None,
        };
    }
    let option = |name| arguments.and_then(|arguments| arguments.find_keyword(name));
    Declared {
        name: match option("name").map(|kw| &kw.value) {
            None => Some(function.name.to_string()),
            Some(Expr::StringLiteral(name)) => Some(name.value.to_str().to_owned()),
            Some(_) => None,
        },
        autouse: match option("autouse").map(|kw| &kw.value) {
            None => Some(false),
            Some(Expr::BooleanLiteral(literal)) => Some(literal.value),
            Some(_) => None,
        },
    }
}

/// A decorator's callee, and its arguments when it is called.
pub(super) fn parts(expr: &Expr) -> (&Expr, Option<&Arguments>) {
    match expr {
        Expr::Call(call) => (&call.func, Some(&call.arguments)),
        _ => (expr, None),
    }
}

fn dotted(expr: &Expr) -> Option<String> {
    match expr {
        Expr::Name(name) => Some(name.id.to_string()),
        Expr::Attribute(attribute) => {
            Some(format!("{}.{}", dotted(&attribute.value)?, attribute.attr))
        }
        _ => None,
    }
}
