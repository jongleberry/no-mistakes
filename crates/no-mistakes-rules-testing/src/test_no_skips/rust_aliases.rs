use super::rust_mod_files::{load_external_module, ModuleFileLoader};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use syn::{Item, UseTree, Visibility};

type ModuleBindings = HashMap<String, (Vec<String>, bool)>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum TestPathResolution {
    Test,
    NotTest,
    UnresolvedModule(String),
}

#[derive(Default)]
pub(super) struct ModuleUseIndex {
    modules: HashMap<Vec<String>, ModuleBindings>,
    unresolved_modules: HashSet<Vec<String>>,
}

impl ModuleUseIndex {
    pub(super) fn build(
        root_file: &Path,
        items: &[Item],
        load_file: ModuleFileLoader<'_>,
    ) -> Result<Self, String> {
        let mut index = Self::default();
        let mut visited = HashSet::from([root_file.to_path_buf()]);
        index.collect_module(Vec::new(), root_file, &[], items, load_file, &mut visited)?;
        Ok(index)
    }

    fn collect_module(
        &mut self,
        mod_path: Vec<String>,
        current_file: &Path,
        inline_trail: &[String],
        items: &[Item],
        load_file: ModuleFileLoader<'_>,
        visited: &mut HashSet<PathBuf>,
    ) -> Result<(), String> {
        let mut bindings = ModuleBindings::new();
        for item in items {
            if let Item::Use(import) = item {
                let exported = !matches!(import.vis, Visibility::Inherited);
                collect_use(&import.tree, &mut Vec::new(), exported, &mut bindings);
            }
        }
        self.modules.insert(mod_path.clone(), bindings);
        for item in items {
            let Item::Mod(module) = item else {
                continue;
            };
            let mut child = mod_path.clone();
            child.push(module.ident.to_string());
            if let Some((_, inner)) = &module.content {
                let mut child_trail = inline_trail.to_vec();
                child_trail.push(module.ident.to_string());
                self.collect_module(child, current_file, &child_trail, inner, load_file, visited)?;
            } else if let Some((file_path, parsed)) =
                load_external_module(current_file, inline_trail, module, load_file, visited)?
            {
                self.collect_module(child, &file_path, &[], &parsed.items, load_file, visited)?;
            } else {
                self.unresolved_modules.insert(child);
            }
        }
        Ok(())
    }

    pub(super) fn resolve_test_path(
        &self,
        current_mod: &[String],
        segs: &[String],
    ) -> TestPathResolution {
        self.resolve_test(current_mod, segs, false, &mut HashSet::new())
    }

    fn resolve_test(
        &self,
        current_mod: &[String],
        segs: &[String],
        require_exported: bool,
        seen_bindings: &mut HashSet<(Vec<String>, String)>,
    ) -> TestPathResolution {
        if known_test(segs) {
            return TestPathResolution::Test;
        }
        let Some((head, tail)) = segs.split_first() else {
            return TestPathResolution::NotTest;
        };
        if head == "self" {
            return self.resolve_test(current_mod, tail, require_exported, seen_bindings);
        }
        if head == "super" {
            return if current_mod.is_empty() {
                TestPathResolution::NotTest
            } else {
                self.resolve_test(
                    &current_mod[..current_mod.len() - 1],
                    tail,
                    false,
                    seen_bindings,
                )
            };
        }
        if head == "crate" {
            return self.resolve_test(&[], tail, false, seen_bindings);
        }
        let mut unresolved = None;
        if let Some((target, exported)) = self
            .modules
            .get(current_mod)
            .and_then(|bindings| bindings.get(head))
        {
            if (!require_exported || *exported)
                && seen_bindings.insert((current_mod.to_vec(), head.clone()))
            {
                let mut expanded = target.clone();
                expanded.extend_from_slice(tail);
                match self.resolve_test(current_mod, &expanded, false, seen_bindings) {
                    TestPathResolution::Test => return TestPathResolution::Test,
                    TestPathResolution::UnresolvedModule(name) => unresolved = Some(name),
                    TestPathResolution::NotTest => {}
                }
            }
        }
        if !tail.is_empty() {
            let mut child_mod = current_mod.to_vec();
            child_mod.push(head.clone());
            if self.modules.contains_key(&child_mod) {
                return self.resolve_test(&child_mod, tail, true, seen_bindings);
            }
            if self.unresolved_modules.contains(&child_mod) {
                return TestPathResolution::UnresolvedModule(child_mod.join("::"));
            }
        }
        unresolved.map_or(
            TestPathResolution::NotTest,
            TestPathResolution::UnresolvedModule,
        )
    }
}

fn collect_use(
    tree: &UseTree,
    path: &mut Vec<String>,
    exported: bool,
    bindings: &mut ModuleBindings,
) {
    match tree {
        UseTree::Path(part) => {
            path.push(part.ident.to_string());
            collect_use(&part.tree, path, exported, bindings);
            path.pop();
        }
        UseTree::Group(group) => {
            for child in &group.items {
                collect_use(child, path, exported, bindings);
            }
        }
        UseTree::Name(name) => {
            path.push(name.ident.to_string());
            bindings.insert(name.ident.to_string(), (path.clone(), exported));
            path.pop();
        }
        UseTree::Rename(rename) => {
            path.push(rename.ident.to_string());
            bindings.insert(rename.rename.to_string(), (path.clone(), exported));
            path.pop();
        }
        UseTree::Glob(_) => {}
    }
}

pub(super) fn known_test(segs: &[String]) -> bool {
    let refs: Vec<&str> = segs.iter().map(String::as_str).collect();
    matches!(
        refs.as_slice(),
        ["test"]
            | ["core", "prelude", "v1", "test"]
            | ["tokio", "test"]
            | ["async_std", "test"]
            | ["actix_rt", "test"]
            | ["rstest"]
    )
}
