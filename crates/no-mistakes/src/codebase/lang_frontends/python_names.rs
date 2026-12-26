//! Follow Python bindings through the modules selected by the import resolver.
use super::super::facts::LangFactMap;
use super::imports::{prefix_package, resolve_relative};
use ruff_python_ast::visitor::{walk_expr, Visitor};
use ruff_python_ast::{Expr, ModModule, Stmt};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct Names {
    // Local spelling -> (module, original spelling).
    bindings: BTreeMap<String, (String, String)>,
    modules: BTreeMap<String, String>,
    stars: Vec<String>,
    declared: BTreeSet<String>,
    uses: BTreeSet<(String, String)>,
}

impl Names {
    pub(super) fn read(
        tree: &ModModule,
        path: &Path,
        package: Option<&str>,
        root: Option<&Path>,
    ) -> Self {
        let mut names = Self::default();
        for stmt in &tree.body {
            match stmt {
                Stmt::ClassDef(class) => {
                    names.declared.insert(class.name.to_string());
                }
                Stmt::FunctionDef(function) => {
                    names.declared.insert(function.name.to_string());
                }
                Stmt::Import(import) => {
                    for alias in &import.names {
                        let local = alias.asname.as_ref().unwrap_or(&alias.name);
                        names
                            .modules
                            .insert(local.to_string(), alias.name.to_string());
                    }
                }
                Stmt::ImportFrom(import) => {
                    let mut module = import
                        .module
                        .as_ref()
                        .map(ToString::to_string)
                        .unwrap_or_default();
                    if import.level > 0 {
                        let relative = ".".repeat(import.level as usize) + &module;
                        let Some(target) = resolve_relative(&relative, path, root) else {
                            continue;
                        };
                        module = prefix_package(package, target);
                    }
                    for alias in &import.names {
                        let name = alias.name.as_str();
                        if name == "*" {
                            names.stars.push(module.clone());
                            continue;
                        }
                        let local = alias.asname.as_ref().unwrap_or(&alias.name).to_string();
                        names
                            .modules
                            .insert(local.clone(), format!("{module}.{name}"));
                        names
                            .bindings
                            .insert(local, (module.clone(), name.to_owned()));
                        names.uses.insert((module.clone(), name.to_owned()));
                    }
                }
                _ => {}
            }
        }
        names.visit_body(&tree.body);
        names
    }
}

impl<'a> Visitor<'a> for Names {
    fn visit_expr(&mut self, expr: &'a Expr) {
        match expr {
            Expr::Name(name)
                if name.ctx.is_load() && !self.bindings.contains_key(name.id.as_str()) =>
            {
                if !self.stars.is_empty() && !self.declared.contains(name.id.as_str()) {
                    self.uses.insert((String::new(), name.id.to_string()));
                }
            }
            Expr::Attribute(attr) => {
                let mut base = attr.value.as_ref();
                let mut parts = Vec::new();
                while let Expr::Attribute(part) = base {
                    parts.push(part.attr.as_str());
                    base = &part.value;
                }
                if let Expr::Name(name) = base {
                    parts.push(name.id.as_str());
                    parts.reverse();
                    if let Some(module) = self.modules.get(&parts.join(".")) {
                        self.uses.insert((module.clone(), attr.attr.to_string()));
                    }
                }
            }
            _ => {}
        }
        walk_expr(self, expr);
    }
}

pub(super) type Modules = BTreeMap<PathBuf, BTreeMap<String, PathBuf>>;

pub(super) fn link(facts: &mut LangFactMap, names: &BTreeMap<PathBuf, Names>, modules: &Modules) {
    for (source, scope) in names {
        for (module, name) in &scope.uses {
            // Keep the existing reference surface (type-like names).
            if !facts.files[source].references.contains(name) {
                continue;
            }
            // A bare load can come from any star. Judge the candidates together.
            let mut pending = if module.is_empty() {
                scope
                    .stars
                    .iter()
                    .map(|star| (source, star, name))
                    .collect()
            } else {
                vec![(source, module, name)]
            };
            let mut seen = BTreeSet::new();
            let mut found = BTreeSet::new();
            while let Some((from, module, name)) = pending.pop() {
                let Some(target) = imported_file(facts, modules, from, module) else {
                    continue;
                };
                if !seen.insert((target, name)) {
                    continue;
                }
                let Some(next) = names.get(target) else {
                    continue;
                };
                if next.declared.contains(name) {
                    found.insert((target.clone(), name.clone()));
                } else if let Some((module, original)) = next.bindings.get(name) {
                    pending.push((target, module, original));
                } else if !name.starts_with('_') {
                    pending.extend(next.stars.iter().map(|module| (target, module, name)));
                }
            }
            if found.len() == 1 {
                for (target, original) in found {
                    if source != &target {
                        facts
                            .resolved_references
                            .entry(source.clone())
                            .or_default()
                            .entry(original)
                            .or_default()
                            .insert(target);
                    }
                }
            }
        }
    }
}

fn imported_file<'a>(
    facts: &'a LangFactMap,
    modules: &'a Modules,
    from: &Path,
    module: &str,
) -> Option<&'a PathBuf> {
    if let Some(path) = modules.get(from)?.get(module) {
        return Some(path);
    }
    // Relative imports in nested configured packages carry a path prefix.
    // These use the same exact index as import edges.
    let mut paths = facts
        .files_by_module
        .get(module)?
        .iter()
        .filter(|p| facts.files[*p].package == facts.files[from].package);
    let path = paths.next()?;
    paths.next().is_none().then_some(path)
}
