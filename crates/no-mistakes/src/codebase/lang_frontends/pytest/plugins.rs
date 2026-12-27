//! Pytest loads plugins during collection, even for tests with no imports.
use super::{resolve::Files, Kind, LangFactMap};
use ruff_python_ast::{Expr, ModModule, Stmt};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

pub(super) fn declared(module: &ModModule) -> BTreeSet<String> {
    let mut names = BTreeSet::new();
    for stmt in &module.body {
        let Some(value) = declaration(stmt) else {
            continue;
        };
        if !matches!(stmt, Stmt::AugAssign(_)) {
            names.clear();
        }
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
    inventory: &[PathBuf],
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
    for (path, depth) in configured(inventory.iter(), layout.configured_plugins()) {
        if facts.files.contains_key(&path) {
            paths.insert(path.clone());
        }
        paths.extend(
            path.ancestors()
                .skip(1)
                .take(depth)
                .map(|dir| dir.join("__init__.py"))
                .filter(|init| facts.files.contains_key(init)),
        );
    }
    paths
}

/// Index requested suffixes once. Keep every local candidate when the early
/// import is ambiguous, including plugins under src and package plugins.
fn configured<'a>(
    files: impl Iterator<Item = &'a PathBuf>,
    names: &crate::fx::FxHashSet<String>,
) -> BTreeMap<PathBuf, usize> {
    if names.is_empty() {
        return BTreeMap::new();
    }
    let mut suffixes = crate::fx::FxHashMap::default();
    for name in names {
        let module: PathBuf = name.split('.').collect();
        let depth = name.matches('.').count();
        suffixes.insert(module.with_extension("py"), depth);
        suffixes.insert(module, depth + 1);
    }
    let mut visited = crate::fx::FxHashSet::default();
    let mut matches = BTreeMap::new();
    for file in files {
        for path in file.ancestors() {
            // A visible descendant establishes a namespace directory even
            // when it contains only resources. Visit each directory once.
            if !visited.insert(path) {
                break;
            }
            let depth = path
                .ancestors()
                .skip(1)
                .filter_map(|base| suffixes.get(path.strip_prefix(base).ok()?))
                .max();
            if let Some(depth) = depth {
                let key = if path == file {
                    file.clone()
                } else {
                    path.join("__init__.py")
                };
                matches.insert(key, *depth);
            }
        }
    }
    matches
}

#[cfg(all(test, any(nm_shard_all, nm_shard_2)))]
#[test]
fn configured_plugins_scan_files_once_for_all_names() {
    let paths = [
        PathBuf::from("src/shop/plugin.py"),
        PathBuf::from("shop/tools/__init__.py"),
    ];
    let names = ["shop.plugin".to_owned(), "shop.tools".to_owned()]
        .into_iter()
        .collect();
    let mut visits = 0;
    let matches = configured(paths.iter().inspect(|_| visits += 1), &names);
    assert_eq!(visits, paths.len());
    assert_eq!(matches[&paths[0]], 1);
    assert_eq!(matches[&paths[1]], 2);
}
