//! Pytest loads plugins during collection, even for tests with no imports.
use super::{resolve::Files, Kind, LangFactMap};
use ruff_python_ast::{Expr, ModModule, Stmt};
use std::collections::BTreeSet;
use std::path::PathBuf;

pub(super) fn declared(module: &ModModule) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for stmt in &module.body {
        let Stmt::Assign(assign) = stmt else { continue };
        if !assign
            .targets
            .iter()
            .any(|t| matches!(t, Expr::Name(n) if n.id.as_str() == "pytest_plugins"))
        {
            continue;
        }
        let items = match assign.value.as_ref() {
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

pub(super) fn collection_files(facts: &LangFactMap, files: &Files) -> BTreeSet<PathBuf> {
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
        for plugin in &file.plugins {
            // Importing a dotted plugin also executes its regular parents,
            // including ones separated by namespace package directories.
            let mut name = plugin.as_str();
            loop {
                if let Some(found) = facts.files_by_module.get(name) {
                    paths.extend(found.iter().cloned());
                }
                let Some((parent, _)) = name.rsplit_once('.') else {
                    break;
                };
                name = parent;
            }
        }
    }
    paths
}
