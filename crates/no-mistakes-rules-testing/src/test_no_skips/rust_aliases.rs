use std::collections::{HashMap, HashSet};
use syn::{Item, UseTree, Visibility};

type ModuleBindings = HashMap<String, Vec<(Vec<String>, bool)>>;

#[derive(Default)]
pub(super) struct ModuleUseIndex {
    modules: HashMap<Vec<String>, ModuleBindings>,
}

impl ModuleUseIndex {
    pub(super) fn build(items: &[Item]) -> Self {
        let mut index = Self::default();
        index.collect_module(Vec::new(), items);
        index
    }

    fn collect_module(&mut self, mod_path: Vec<String>, items: &[Item]) {
        let mut bindings = ModuleBindings::new();
        for item in items {
            if let Item::Use(import) = item {
                let exported = !matches!(import.vis, Visibility::Inherited);
                collect_use(&import.tree, &mut Vec::new(), exported, &mut bindings);
            }
        }
        self.modules.insert(mod_path.clone(), bindings);
        for item in items {
            if let Item::Mod(module) = item {
                if let Some((_, inner)) = &module.content {
                    let mut child = mod_path.clone();
                    child.push(module.ident.to_string());
                    self.collect_module(child, inner);
                }
            }
        }
    }

    pub(super) fn is_test_path(&self, current_mod: &[String], segs: &[String]) -> bool {
        self.resolve_test(current_mod, segs, false, current_mod, &mut HashSet::new())
    }

    fn resolve_test(
        &self,
        current_mod: &[String],
        segs: &[String],
        require_exported: bool,
        caller_mod: &[String],
        seen_bindings: &mut HashSet<(Vec<String>, String, usize)>,
    ) -> bool {
        let Some((head, tail)) = segs.split_first() else {
            return false;
        };
        if head == "self" {
            return self.resolve_test(
                current_mod,
                tail,
                require_exported,
                caller_mod,
                seen_bindings,
            );
        }
        if head == "super" {
            return !current_mod.is_empty()
                && self.resolve_test(
                    &current_mod[..current_mod.len() - 1],
                    tail,
                    false,
                    caller_mod,
                    seen_bindings,
                );
        }
        if head == "crate" {
            return self.resolve_test(&[], tail, false, caller_mod, seen_bindings);
        }
        let mut shadowed = false;
        if let Some(alternatives) = self
            .modules
            .get(current_mod)
            .and_then(|bindings| bindings.get(head))
        {
            for (index, (target, exported)) in alternatives.iter().enumerate() {
                // A local identity import changes nothing. Across a module boundary,
                // expanding a visible re-export turns the lookup into a local one.
                if !require_exported && target.as_slice() == std::slice::from_ref(head) {
                    continue;
                }
                if !require_exported || *exported || caller_mod.starts_with(current_mod) {
                    shadowed = true;
                    if seen_bindings.insert((current_mod.to_vec(), head.clone(), index)) {
                        let mut expanded = target.clone();
                        expanded.extend_from_slice(tail);
                        if self.resolve_test(
                            current_mod,
                            &expanded,
                            false,
                            caller_mod,
                            seen_bindings,
                        ) {
                            return true;
                        }
                    }
                }
            }
        }
        if !tail.is_empty() {
            let mut child_mod = current_mod.to_vec();
            child_mod.push(head.clone());
            if self.modules.contains_key(&child_mod) {
                return self.resolve_test(&child_mod, tail, true, caller_mod, seen_bindings);
            }
        }
        !shadowed && !require_exported && known_test(segs)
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
            bindings
                .entry(name.ident.to_string())
                .or_default()
                .push((path.clone(), exported));
            path.pop();
        }
        UseTree::Rename(rename) => {
            path.push(rename.ident.to_string());
            bindings
                .entry(rename.rename.to_string())
                .or_default()
                .push((path.clone(), exported));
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
