//! Prove that a project base supplies no runnable methods. Missing or
//! ambiguous providers keep the test in the plan.
mod definition;

use super::cases::{helper_statement, Cases};
use super::{is_test_name, read_frontend_source, SourceStore, Stmt};
use crate::codebase::lang_frontends::package_initializers;
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Default)]
pub(in super::super) struct Bases {
    modules: OnceLock<BTreeMap<OsString, Vec<PathBuf>>>,
}

impl Bases {
    pub(super) fn provider(
        &self,
        sources: &SourceStore,
        path: &Path,
        level: u32,
        module: &str,
    ) -> Option<PathBuf> {
        let modules = self.modules.get_or_init(|| {
            let mut modules = BTreeMap::<OsString, Vec<PathBuf>>::new();
            for path in sources.inventory().as_paths() {
                if path.extension().is_some_and(|ext| ext == "py") {
                    let stem = if path.ends_with("__init__.py") {
                        path.parent().and_then(Path::file_name)
                    } else {
                        path.file_stem()
                    }
                    .unwrap_or_default()
                    .to_owned();
                    modules.entry(stem).or_default().push(path.clone());
                }
            }
            modules
        });
        let suffix = PathBuf::from_iter(module.split('.')).with_extension("py");
        let candidates = modules.get(suffix.file_stem()?)?;
        let package = suffix.with_extension("").join("__init__.py");
        let relative_root = match level {
            0 => None,
            _ => Some(path.ancestors().nth(level as usize)?),
        };
        let mut matching = candidates.iter().filter(|candidate| match relative_root {
            None => candidate.ends_with(&suffix) || candidate.ends_with(&package),
            Some(dir) => dir.join(&suffix) == **candidate || dir.join(&package) == **candidate,
        });
        let first = matching.next()?;
        // A package can expose a different object under the submodule name.
        // Do not prove emptiness against a competing file in that case.
        // Leading dots name one more package, regardless of how far up they go.
        let initializers = package_initializers(first, module)
            .chain(relative_root.map(|dir| dir.join("__init__.py")));
        for (init, member) in initializers.zip(module.rsplit('.')) {
            if modules
                .get(init.parent()?.file_name()?)
                .is_some_and(|paths| paths.contains(&init))
                && could_shadow(sources, &init, member)
            {
                return None;
            }
        }
        (!first.ends_with("__init__.py") && matching.next().is_none()).then(|| first.clone())
    }

    pub(in super::super) fn may_supply(
        &self,
        sources: &SourceStore,
        path: &Path,
        level: u32,
        name: &str,
        local: &dyn Fn(&str) -> bool,
    ) -> bool {
        let mut pending = vec![(path.to_owned(), level, name.to_owned())];
        let mut seen = BTreeSet::new();
        while let Some((source, level, qualified)) = pending.pop() {
            let Some((module, name)) = qualified.rsplit_once('.') else {
                return true;
            };
            let Some(provider) = self.provider(sources, &source, level, module) else {
                return true;
            };
            if !seen.insert((provider.clone(), name.to_owned())) {
                continue;
            }
            let Ok(text) = read_frontend_source(&provider, sources) else {
                return true;
            };
            let Ok(tree) = sources.python_module(&provider, &text) else {
                return true;
            };
            let mut cases = Cases::default();
            let mut found = false;
            for stmt in &tree.body {
                // Assignments, calls and compound statements can mutate or
                // replace the class after its definition.
                match stmt {
                    Stmt::Import(_) | Stmt::ImportFrom(_) if !found => cases.import(stmt, local),
                    Stmt::ClassDef(_) => {}
                    Stmt::Expr(expr) if expr.value.is_string_literal_expr() => {}
                    Stmt::FunctionDef(f)
                        if f.decorator_list.is_empty() && f.name.as_str() != name =>
                    {
                        cases.shadow(f.name.as_str());
                    }
                    _ => return true,
                }
                let Stmt::ClassDef(class) = stmt else {
                    continue;
                };
                if class.name.as_str() != name {
                    cases.shadow(class.name.as_str());
                    continue;
                }
                if found
                    || !class.decorator_list.is_empty()
                    || !class.keywords().is_empty()
                    || class.body.iter().any(|stmt| {
                        !helper_statement(stmt)
                            || matches!(stmt, Stmt::FunctionDef(f) if is_test_name(f.name.as_str()) || f.name.as_str() == "__init_subclass__")
                    })
                {
                    return true;
                }
                found = true;
                for base in class.bases() {
                    if cases.standard(base) {
                        continue;
                    }
                    let Some((level, name)) = cases.project_base(base) else {
                        return true;
                    };
                    pending.push((provider.clone(), level, name));
                }
            }
            if !found {
                return true;
            }
        }
        false
    }
}

// Inspect bindings only. Package dependency traversal belongs to the import
// resolver. Unknown executable statements keep the subclass in the plan.
fn could_shadow(sources: &SourceStore, init: &Path, member: &str) -> bool {
    let Ok(text) = read_frontend_source(init, sources) else {
        return true;
    };
    let Ok(tree) = sources.python_module(init, &text) else {
        return true;
    };
    tree.body.iter().any(|stmt| match stmt {
        Stmt::Pass(_) => false,
        Stmt::Expr(expr) => !expr.value.is_string_literal_expr(),
        Stmt::Import(import) => import.names.iter().any(|alias| {
            let root = alias.name.split('.').next().unwrap_or_default();
            alias.asname.as_ref().map_or(root, |id| id.as_str()) == member
        }),
        Stmt::ImportFrom(import) => import.names.iter().any(|alias| {
            let binding = alias.asname.as_ref().unwrap_or(&alias.name).as_str();
            binding == "*"
                || (binding == member
                    && !(import.level == 1
                        && import.module.is_none()
                        && alias.name.as_str() == member))
        }),
        Stmt::FunctionDef(f) => {
            f.name.as_str() == member
                || f.name.as_str() == "__getattr__"
                || !f.decorator_list.is_empty()
                || definition::may_rebind(stmt, member)
        }
        Stmt::ClassDef(c) => {
            c.name.as_str() == member
                || !c.decorator_list.is_empty()
                || definition::may_rebind(stmt, member)
        }
        Stmt::Assign(assign) if assign.value.is_literal_expr() => assign
            .targets
            .iter()
            .any(|t| !matches!(t, ruff_python_ast::Expr::Name(name) if name.id.as_str() != member)),
        _ => true,
    })
}
