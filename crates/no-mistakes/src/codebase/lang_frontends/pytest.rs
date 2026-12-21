mod resolve;
pub(crate) use resolve::providers;

use super::{LangFactMap, LangFileFacts};
use crate::codebase::ts_source::SourceStore;
use ruff_python_ast::{Expr, Stmt, StmtFunctionDef};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Fixtures {
    module: Scope,
    classes: Vec<Scope>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Scope {
    definitions: BTreeMap<String, Vec<String>>,
    requests: Vec<String>,
    dynamic_name: bool,
}

impl SourceStore {
    pub(crate) fn record_python_error(&self, path: &Path, message: String) {
        self.python_errors
            .get_or_init(Default::default)
            .insert(path.to_owned(), message);
    }

    #[doc(hidden)]
    pub fn python_fixture_errors(&self) -> BTreeMap<PathBuf, String> {
        self.python_errors
            .get()
            .into_iter()
            .flat_map(|errors| errors.iter())
            .map(|entry| (entry.key().clone(), entry.value().clone()))
            .collect()
    }
}

pub(super) fn extract(path: &Path, source: &str, sources: &SourceStore) -> Option<Fixtures> {
    let name = path.file_name()?.to_str()?;
    let provider = name == "conftest.py";
    if !provider
        && !name.starts_with("test_")
        && !name.ends_with("_test.py")
        && name != "tests.py"
        && !path.ancestors().any(|dir| dir.ends_with("tests"))
    {
        return None;
    }
    let parsed = ruff_python_parser::parse_module(source)
        .map_err(|error| {
            sources.record_python_error(path, error.to_string());
        })
        .ok()?;
    let mut facts = Fixtures::default();
    let mut decorators = BTreeSet::new();
    for stmt in &parsed.syntax().body {
        match stmt {
            Stmt::Import(import) => {
                for alias in &import.names {
                    if alias.name.as_str() == "pytest" {
                        decorators.insert(format!(
                            "{}.fixture",
                            alias.asname.as_ref().unwrap_or(&alias.name)
                        ));
                    }
                }
            }
            Stmt::ImportFrom(import)
                if import.level == 0 && import.module.as_deref() == Some("pytest") =>
            {
                for alias in &import.names {
                    if alias.name.as_str() == "fixture" {
                        decorators.insert(alias.asname.as_ref().unwrap_or(&alias.name).to_string());
                    }
                }
            }
            Stmt::FunctionDef(function) => {
                facts.module.collect(function, provider, false, &decorators);
            }
            Stmt::ClassDef(class) if !provider && class.name.starts_with("Test") => {
                let mut scope = Scope::default();
                for item in &class.body {
                    if let Stmt::FunctionDef(function) = item {
                        scope.collect(function, false, true, &decorators);
                    }
                }
                facts.classes.push(scope);
            }
            _ => {}
        }
    }
    if facts.module.dynamic_name || facts.classes.iter().any(|scope| scope.dynamic_name) {
        sources.record_python_error(path, "unresolved non-literal pytest fixture name".into());
    }
    Some(facts)
}

impl Scope {
    fn collect(
        &mut self,
        function: &StmtFunctionDef,
        provider: bool,
        method: bool,
        decorators: &BTreeSet<String>,
    ) {
        let params = &function.parameters;
        let arguments = params
            .args
            .iter()
            .skip(usize::from(method))
            .chain(&params.kwonlyargs)
            .filter(|p| p.default.is_none())
            .map(|p| p.parameter.name.to_string());
        match fixture_name(function, decorators) {
            Some(Ok(name)) => {
                self.definitions.insert(name, arguments.collect());
            }
            Some(Err(())) => self.dynamic_name = true,
            None if !provider && function.name.starts_with("test") => {
                self.requests.extend(arguments);
            }
            None => {}
        }
    }
}

fn fixture_name(
    function: &StmtFunctionDef,
    decorators: &BTreeSet<String>,
) -> Option<Result<String, ()>> {
    function.decorator_list.iter().find_map(|decorator| {
        let (expr, arguments) = match &decorator.expression {
            Expr::Call(call) => (call.func.as_ref(), Some(&call.arguments)),
            expr => (expr, None),
        };
        let key = match expr {
            Expr::Attribute(attr) => {
                let Expr::Name(module) = attr.value.as_ref() else {
                    return None;
                };
                format!("{}.{}", module.id, attr.attr)
            }
            Expr::Name(n) => n.id.to_string(),
            _ => return None,
        };
        if !decorators.contains(&key) {
            return None;
        }
        let Some(arguments) = arguments else {
            return Some(Ok(function.name.to_string()));
        };
        // Unpacked options can rename the fixture and change which provider it shadows.
        if arguments.keywords.iter().any(|kw| kw.arg.is_none()) {
            return Some(Err(()));
        }
        match arguments.find_keyword("name").map(|kw| &kw.value) {
            Some(Expr::StringLiteral(s)) => Some(Ok(s.value.to_str().to_owned())),
            None => Some(Ok(function.name.to_string())),
            _ => Some(Err(())),
        }
    })
}
