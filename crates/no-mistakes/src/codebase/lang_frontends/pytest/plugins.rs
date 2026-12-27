//! Pytest loads plugins during collection, even for tests with no imports.
use super::{resolve::Files, Kind, LangFactMap};
use ruff_python_ast::{Expr, ModModule, Stmt};
use std::collections::BTreeSet;
use std::path::PathBuf;

pub(super) fn declared(module: &ModModule) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for stmt in &module.body {
        let Some(value) = declaration(stmt) else {
            continue;
        };
        let items = match value {
            Expr::List(list) => list.elts.as_slice(),
            Expr::Tuple(tuple) => tuple.elts.as_slice(),
            value => std::slice::from_ref(value),
        };
        for item in items {
            if let Expr::StringLiteral(value) = item {
                names.extend(
                    value
                        .value
                        .to_str()
                        .split(',')
                        .map(|name| name.trim().to_owned()),
                );
            }
        }
    }
    names
}

fn declaration(stmt: &Stmt) -> Option<&Expr> {
    let plugins =
        |target: &Expr| matches!(target, Expr::Name(n) if n.id.as_str() == "pytest_plugins");
    match stmt {
        Stmt::Assign(a) if a.targets.iter().any(plugins) => Some(&a.value),
        Stmt::AnnAssign(a) if plugins(&a.target) => a.value.as_deref(),
        Stmt::AugAssign(a) if plugins(&a.target) && a.op == ruff_python_ast::Operator::Add => {
            Some(&a.value)
        }
        _ => None,
    }
}

pub(super) fn collection_files(
    facts: &LangFactMap,
    files: &Files,
    layout: &super::PythonLayout<'_>,
) -> BTreeSet<PathBuf> {
    let mut paths = BTreeSet::new();
    for (path, file) in files {
        if matches!(file.kind, Kind::Test(_) | Kind::Conftest) {
            // Collection stops at the first directory without an initializer.
            paths.extend(
                path.ancestors()
                    .skip(1)
                    .map(|dir| dir.join("__init__.py"))
                    .take_while(|init| facts.files.contains_key(init)),
            );
        }
        if !file.plugins.is_empty() {
            // Plugin imports run for every test collected through this file.
            paths.insert(path.clone());
        }
    }
    for name in layout.configured_plugins() {
        // A plugin can be under src or another configured import root.
        // Keep every possible local match when the early import is ambiguous.
        let module: PathBuf = name.split('.').collect();
        let file = module.with_extension("py");
        let package = module.join("__init__.py");
        for path in facts.files.keys() {
            let depth = if path.ends_with(&file) {
                name.matches('.').count()
            } else if path.ends_with(&package) {
                name.matches('.').count() + 1
            } else {
                continue;
            };
            paths.insert(path.clone());
            paths.extend(
                path.ancestors()
                    .skip(1)
                    .take(depth)
                    .map(|dir| dir.join("__init__.py"))
                    .filter(|init| facts.files.contains_key(init)),
            );
        }
    }
    paths
}
