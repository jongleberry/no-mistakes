use super::rust_mod_files::{
    load_external_module, normalize_module_path, ModuleBindings, RustModuleFacts,
    RustModuleFactsLoader,
};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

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
        root_facts: &RustModuleFacts,
        load_facts: RustModuleFactsLoader<'_>,
    ) -> Result<Self, String> {
        let normalized_root = normalize_module_path(root_file);
        let mut index = Self::default();
        let mut visited = HashSet::from([normalized_root.clone()]);
        index.collect_module(
            Vec::new(),
            &normalized_root,
            &[],
            root_facts,
            load_facts,
            &mut visited,
        )?;
        Ok(index)
    }

    fn collect_module(
        &mut self,
        mod_path: Vec<String>,
        current_file: &Path,
        inline_trail: &[String],
        facts: &RustModuleFacts,
        load_facts: RustModuleFactsLoader<'_>,
        visited: &mut HashSet<PathBuf>,
    ) -> Result<(), String> {
        self.modules
            .insert(mod_path.clone(), facts.bindings.clone());
        for (ident, inner) in &facts.inline_mods {
            let mut child = mod_path.clone();
            child.push(ident.clone());
            let mut child_trail = inline_trail.to_vec();
            child_trail.push(ident.clone());
            self.collect_module(
                child,
                current_file,
                &child_trail,
                inner,
                load_facts,
                visited,
            )?;
        }
        for module in &facts.external_mods {
            let mut child = mod_path.clone();
            child.push(module.ident.clone());
            if let Some((file_path, ext_facts)) =
                load_external_module(current_file, inline_trail, module, load_facts, visited)?
            {
                self.collect_module(
                    child,
                    &file_path,
                    &[],
                    &ext_facts.module,
                    load_facts,
                    visited,
                )?;
                visited.remove(&file_path);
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
        self.resolve_test(current_mod, segs, false, current_mod, &mut HashSet::new())
    }

    fn resolve_test(
        &self,
        current_mod: &[String],
        segs: &[String],
        require_exported: bool,
        caller_mod: &[String],
        seen_bindings: &mut HashSet<(Vec<String>, String, usize)>,
    ) -> TestPathResolution {
        let Some((head, tail)) = segs.split_first() else {
            return TestPathResolution::NotTest;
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
            return if current_mod.is_empty() {
                TestPathResolution::NotTest
            } else {
                self.resolve_test(
                    &current_mod[..current_mod.len() - 1],
                    tail,
                    false,
                    caller_mod,
                    seen_bindings,
                )
            };
        }
        if head == "crate" {
            return self.resolve_test(&[], tail, false, caller_mod, seen_bindings);
        }
        let mut unresolved = None;
        let mut shadowed = false;
        if let Some((binding, alternatives)) = self.modules.get(current_mod).and_then(|bindings| {
            bindings
                .get_key_value(head)
                .or_else(|| bindings.get_key_value("*"))
        }) {
            for (index, (target, exported)) in alternatives.iter().enumerate() {
                // A local identity import changes nothing. Across a module boundary,
                // expanding a visible re-export turns the lookup into a local one.
                if binding != "*"
                    && !require_exported
                    && target.as_slice() == std::slice::from_ref(head)
                {
                    continue;
                }
                if !require_exported || *exported || caller_mod.starts_with(current_mod) {
                    shadowed |= binding != "*";
                    if seen_bindings.insert((current_mod.to_vec(), binding.clone(), index)) {
                        let mut expanded = target.clone();
                        expanded.extend_from_slice(if binding == "*" { segs } else { tail });
                        match self.resolve_test(
                            current_mod,
                            &expanded,
                            false,
                            caller_mod,
                            seen_bindings,
                        ) {
                            TestPathResolution::Test => return TestPathResolution::Test,
                            TestPathResolution::UnresolvedModule(name) => unresolved = Some(name),
                            TestPathResolution::NotTest => {}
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
            if self.unresolved_modules.contains(&child_mod) {
                return TestPathResolution::UnresolvedModule(child_mod.join("::"));
            }
        }
        if !shadowed && !require_exported && known_test(segs) {
            return TestPathResolution::Test;
        }
        unresolved.map_or(
            TestPathResolution::NotTest,
            TestPathResolution::UnresolvedModule,
        )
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
