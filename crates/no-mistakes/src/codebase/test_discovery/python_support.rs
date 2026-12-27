//! Python files that a test glob matches by folder although they hold no tests.
//!
//! `**/tests/**/*.py` also matches `conftest.py`, factories and other helpers.
//! Planning one of them as a test runs a command that collects nothing and
//! hides the tests that use it.

use super::python_layout::PythonLayout;
mod bases;
mod cases;
mod mixins;
use crate::codebase::{
    lang_frontends::{pytest::names::Names, source_text::read_frontend_source},
    ts_source::SourceStore,
};
pub(super) use bases::Bases;
use cases::Scope;
use rayon::prelude::*;
use ruff_python_ast::statement_visitor::{walk_stmt, StatementVisitor};
use ruff_python_ast::{Expr, ModModule, Stmt, StmtFunctionDef, StmtImportFrom};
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
/// keep conventional test names unless the module only defines setup cases. A file stays a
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
        match read_frontend_source(path, sources) {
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
pub(super) fn may_define_tests(
    named: bool,
    module: &ModModule,
    is_first_party: &dyn Fn(&str) -> bool,
    may_supply: &dyn Fn(u32, &str) -> bool,
) -> bool {
    let mut evidence = TestEvidence {
        is_first_party,
        may_supply,
        names: Names::read(&module.body),
        mixins: mixins::Mixins::read(&module.body),
        found: false,
        cases: cases::Cases::default(),
    };
    evidence.visit_body(&module.body);
    // A named file may generate tests alongside a setup class. Only drop the
    // filename safeguard when every definition is a known helper.
    evidence.found || (named && !evidence.cases.only_helpers(&module.body))
}

struct TestEvidence<'s> {
    may_supply: &'s dyn Fn(u32, &str) -> bool,
    is_first_party: &'s dyn Fn(&str) -> bool,
    names: Names,
    mixins: mixins::Mixins,
    cases: cases::Cases,
    found: bool,
}

impl<'a> StatementVisitor<'a> for TestEvidence<'_> {
    fn visit_stmt(&mut self, stmt: &'a Stmt) {
        self.cases.import(stmt, self.is_first_party);
        let found = match stmt {
            // A nested function is never collected, so its body is not searched.
            Stmt::FunctionDef(function) => self.is_test_function(function),
            Stmt::ClassDef(class) => {
                let inherited = self.cases.inherits(class, self.may_supply);
                let enclosing = std::mem::take(&mut self.cases);
                if self.mixins.possible_case(class) {
                    self.cases.scope = Scope::PossibleCase;
                }
                self.visit_body(&class.body);
                self.cases = enclosing;
                self.cases.shadow(class.name.as_str());
                inherited
            }
            Stmt::ImportFrom(import) => self.imports_tests(import),
            Stmt::Assign(assign) => assign
                .targets
                .iter()
                .any(|target| self.binds_test(target, &assign.value)),
            Stmt::AnnAssign(assign) => {
                let value = assign.value.as_deref();
                value.is_some_and(|value| self.binds_test(&assign.target, value))
            }
            Stmt::Expr(statement) => adds_names(&statement.value),
            _ => {
                let previous = std::mem::replace(&mut self.cases.conditional, true);
                walk_stmt(self, stmt);
                self.cases.conditional = previous;
                false
            }
        };
        self.found |= found;
    }
}

impl TestEvidence<'_> {
    /// `@pytest.fixture def test_client()` is a provider, not a test.
    fn is_test_function(&self, function: &StmtFunctionDef) -> bool {
        self.cases.scope.is_test_name(function.name.as_str()) && !self.names.has_fixture(function)
    }

    /// `from .cases import *` can re-export tests. `TestClient` from a web
    /// framework cannot, so an absolute import must name something in the
    /// repository.
    fn imports_tests(&self, import: &StmtImportFrom) -> bool {
        import.names.iter().any(|alias| {
            let bound = alias.asname.as_ref().unwrap_or(&alias.name).as_str();
            bound == "*" || self.cases.scope.is_test_name(bound)
        }) && (import.level > 0
            || import.module.as_ref().is_none_or(|module| {
                (self.is_first_party)(module.split('.').next().unwrap_or_default())
            }))
    }

    /// Unpacking binds the elements, so a container on the right proves nothing. A
    /// computed target such as `globals()[name]` can bind any name.
    fn binds_test(&self, target: &Expr, value: &Expr) -> bool {
        match target {
            Expr::Name(name) => self.cases.scope.is_test_name(name.id.as_str()) && !is_data(value),
            Expr::Tuple(_) | Expr::List(_) => self.has_test_name(target),
            Expr::Subscript(subscript) => subscript.value.is_call_expr(),
            _ => false,
        }
    }

    fn has_test_name(&self, target: &Expr) -> bool {
        match target {
            Expr::Name(name) => self.cases.scope.is_test_name(name.id.as_str()),
            Expr::Tuple(tuple) => tuple.elts.iter().any(|item| self.has_test_name(item)),
            Expr::List(list) => list.elts.iter().any(|item| self.has_test_name(item)),
            Expr::Starred(starred) => self.has_test_name(&starred.value),
            _ => false,
        }
    }
}

/// Literal data is not callable, so `test_users = [...]` is not a test.
fn is_data(value: &Expr) -> bool {
    value.is_literal_expr()
        || matches!(
            value,
            Expr::List(_) | Expr::Tuple(_) | Expr::Dict(_) | Expr::Set(_) | Expr::FString(_)
        )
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
