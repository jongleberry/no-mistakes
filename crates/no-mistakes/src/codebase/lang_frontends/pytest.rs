use super::{LangFactMap, LangFileFacts};
use crate::codebase::ts_source::SourceStore;
use ruff_python_ast::{Expr, Stmt, StmtFunctionDef};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Fixtures {
    definitions: BTreeMap<String, Vec<String>>,
    requests: Vec<String>,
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
            Stmt::FunctionDef(function) => facts.collect(function, provider, false, &decorators),
            Stmt::ClassDef(class) if !provider && class.name.starts_with("Test") => {
                for item in &class.body {
                    if let Stmt::FunctionDef(function) = item {
                        facts.collect(function, false, true, &decorators);
                    }
                }
            }
            _ => {}
        }
    }
    Some(facts)
}

impl Fixtures {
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
        if let Some(name) = fixture_name(function, decorators) {
            self.definitions.insert(name, arguments.collect());
        } else if !provider && function.name.starts_with("test") {
            self.requests.extend(arguments);
        }
    }
}

fn fixture_name(function: &StmtFunctionDef, decorators: &BTreeSet<String>) -> Option<String> {
    function.decorator_list.iter().find_map(|decorator| {
        let (expr, rename) = match &decorator.expression {
            Expr::Call(call) => (call.func.as_ref(), call.arguments.find_keyword("name")),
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
        match rename.map(|kw| &kw.value) {
            Some(Expr::StringLiteral(s)) => Some(s.value.to_str().to_owned()),
            None => Some(function.name.to_string()),
            _ => None,
        }
    })
}

// Resolve dependencies from the requesting test's perspective, including
// overrides of dependencies used by an inherited fixture.
pub(crate) fn providers(test: &LangFileFacts, facts: &LangFactMap) -> BTreeSet<PathBuf> {
    let mut targets = BTreeSet::new();
    let Some(local) = facts.pytest.get(&test.path) else {
        return targets;
    };
    if local.requests.is_empty() {
        return targets;
    }
    let scopes: Vec<_> = std::iter::once(test)
        .chain(
            test.path
                .ancestors()
                .skip(1)
                .filter_map(|dir| facts.files.get(&dir.join("conftest.py")))
                .filter(|file| file.package == test.package),
        )
        .collect();
    let mut pending: Vec<_> = local.requests.iter().map(|name| (name, 0)).collect();
    let mut seen = BTreeSet::new();
    while let Some((name, start)) = pending.pop() {
        if !seen.insert((name, start)) {
            continue;
        }
        for (index, file) in scopes.iter().enumerate().skip(start) {
            let Some(args) = facts
                .pytest
                .get(&file.path)
                .and_then(|f| f.definitions.get(name))
            else {
                continue;
            };
            targets.insert(file.path.clone());
            // A fixture requesting its own name extends the next outer definition.
            pending.extend(
                args.iter()
                    .map(|arg| (arg, if arg == name { index + 1 } else { 0 })),
            );
            break;
        }
    }
    targets
}
