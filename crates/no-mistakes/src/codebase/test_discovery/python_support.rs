//! Python files that a test glob matches by folder although they hold no tests.
//!
//! `**/tests/**/*.py` also matches `conftest.py`, factories and other helpers.
//! Planning one of them as a test runs a command that collects nothing and
//! hides the tests that use it.

use super::python_layout::{is_python_test_name, PythonLayout};
use crate::codebase::{lang_frontends::source_text::read_frontend_source, ts_source::SourceStore};
use rayon::prelude::*;
use ruff_python_ast::statement_visitor::{walk_stmt, StatementVisitor};
use ruff_python_ast::{Expr, ModModule, Stmt, StmtClassDef, StmtFunctionDef, StmtImportFrom};
use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
mod tests;

/// Moves the tests that are proven to hold none to `support`.
#[doc(hidden)]
pub fn split_python_support(
    root: &Path,
    sources: &SourceStore,
    discovered: &mut super::DiscoveredTests,
) {
    let support = python_support_files(root, sources, &discovered.tests);
    discovered.tests.retain(|path| !support.contains(path));
    discovered
        .targets_by_path
        .retain(|path, _| !support.contains(path));
    discovered.support = support;
}

/// The files of `tests` that are proven to hold no tests.
///
/// pytest loads `conftest.py` as a plugin, and collects only its doctests. Runners
/// collect the usual test file names whatever they contain. Any other file stays a
/// test unless it parses, no pytest configuration above it renames tests or runs
/// its doctests, and no statement can define a test.
fn python_support_files(
    root: &Path,
    sources: &SourceStore,
    tests: &[PathBuf],
) -> BTreeSet<PathBuf> {
    let layout = PythonLayout::new(root, sources);
    let is_support = |path: &Path| {
        let name = path.file_name().and_then(OsStr::to_str).unwrap_or_default();
        !is_python_test_name(name)
            && match read_frontend_source(path, sources) {
                Ok(source) if name == "conftest.py" => !layout.runs_doctests(path, &source),
                Ok(source) => {
                    let module = sources.python_module(path, &source);
                    module.is_ok_and(|module| !layout.may_hold_tests(path, &source, &module))
                }
                Err(error) => {
                    sources.record_python_error(path, error.to_string());
                    name == "conftest.py"
                }
            }
    };
    let support = tests.par_iter().filter(|path| is_support(path));
    support.cloned().collect()
}

/// Whether a statement of `module` can define, inherit or bind a test.
pub(super) fn may_define_tests(module: &ModModule, is_first_party: &dyn Fn(&str) -> bool) -> bool {
    let mut evidence = TestEvidence {
        is_first_party,
        found: false,
    };
    evidence.visit_body(&module.body);
    evidence.found
}

struct TestEvidence<'s> {
    is_first_party: &'s dyn Fn(&str) -> bool,
    found: bool,
}

impl<'a> StatementVisitor<'a> for TestEvidence<'_> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        let found = match stmt {
            // A nested function is never collected, so its body is not searched.
            Stmt::FunctionDef(function) => is_test_function(function),
            Stmt::ClassDef(class) => {
                self.visit_body(&class.body);
                inherits_tests(class)
            }
            Stmt::ImportFrom(import) => self.imports_tests(import),
            Stmt::Assign(assign) => assign
                .targets
                .iter()
                .any(|target| binds_test(target, &assign.value)),
            Stmt::AnnAssign(assign) => {
                let value = assign.value.as_deref();
                value.is_some_and(|value| binds_test(&assign.target, value))
            }
            Stmt::Expr(statement) => adds_names(&statement.value),
            _ => {
                walk_stmt(self, stmt);
                false
            }
        };
        self.found |= found;
    }
}

impl TestEvidence<'_> {
    /// `from .cases import *` can re-export tests. `TestClient` from a web
    /// framework cannot, so an absolute import must name something in the
    /// repository.
    fn imports_tests(&self, import: &StmtImportFrom) -> bool {
        import.names.iter().any(|alias| {
            let bound = alias.asname.as_ref().unwrap_or(&alias.name).as_str();
            bound == "*" || is_test_name(bound)
        }) && (import.level > 0
            || import.module.as_ref().is_none_or(|module| {
                (self.is_first_party)(module.split('.').next().unwrap_or_default())
            }))
    }
}

fn is_test_name(name: &str) -> bool {
    name.starts_with("test") || name.starts_with("Test") || name == "load_tests"
}

/// Literal data is not callable, so `test_users = [...]` is not a test.
fn is_data(value: &Expr) -> bool {
    value.is_literal_expr()
        || matches!(
            value,
            Expr::List(_) | Expr::Tuple(_) | Expr::Dict(_) | Expr::Set(_) | Expr::FString(_)
        )
}

/// Unpacking binds the elements, so a container on the right proves nothing. A
/// computed target such as `globals()[name]` can bind any name.
fn binds_test(target: &Expr, value: &Expr) -> bool {
    match target {
        Expr::Name(name) => is_test_name(name.id.as_str()) && !is_data(value),
        Expr::Tuple(_) | Expr::List(_) => has_test_name(target),
        Expr::Subscript(subscript) => subscript.value.is_call_expr(),
        _ => false,
    }
}

fn has_test_name(target: &Expr) -> bool {
    match target {
        Expr::Name(name) => is_test_name(name.id.as_str()),
        Expr::Tuple(tuple) => tuple.elts.iter().any(has_test_name),
        Expr::List(list) => list.elts.iter().any(has_test_name),
        Expr::Starred(starred) => has_test_name(&starred.value),
        _ => false,
    }
}

/// `setattr(module, name, case)`, `exec(source)` and `globals().update(cases)`.
fn adds_names(value: &Expr) -> bool {
    let Expr::Call(call) = value else {
        return false;
    };
    match call.func.as_ref() {
        Expr::Name(name) => matches!(name.id.as_str(), "setattr" | "exec"),
        Expr::Attribute(method) => method.value.is_call_expr() && method.attr.as_str() == "update",
        _ => false,
    }
}

/// `@pytest.fixture def test_client()` is a provider, not a test.
fn is_test_function(function: &StmtFunctionDef) -> bool {
    is_test_name(function.name.as_str())
        && !function.decorator_list.iter().any(|decorator| {
            let expr = match &decorator.expression {
                Expr::Call(call) => call.func.as_ref(),
                expr => expr,
            };
            last_segment(expr).is_some_and(|name| name.ends_with("fixture"))
        })
}

/// A base class can bring inherited tests. Its name is the only evidence when it
/// comes from another file, so `BaseTests` counts and `Factory` does not.
fn inherits_tests(class: &StmtClassDef) -> bool {
    let bases = class.bases();
    (class.name.starts_with("Test") && !bases.is_empty())
        || bases
            .iter()
            .any(|base| last_segment(base).is_none_or(|name| name.contains("Test")))
}

fn last_segment(expr: &Expr) -> Option<&str> {
    match expr {
        Expr::Name(name) => Some(name.id.as_str()),
        Expr::Attribute(attribute) => Some(attribute.attr.as_str()),
        // `Factory[User]`
        Expr::Subscript(subscript) => last_segment(&subscript.value),
        _ => None,
    }
}
