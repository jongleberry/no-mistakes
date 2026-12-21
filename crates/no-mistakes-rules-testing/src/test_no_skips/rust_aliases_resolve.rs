use super::rust_aliases::{known_test, ModuleUseIndex, TestPathResolution};
use std::collections::HashSet;

const MAX_GLOB_DEPTH: usize = 32;

#[derive(Default)]
struct ResolveSeen {
    bindings: HashSet<(Vec<String>, String, usize)>,
    active_globs: HashSet<(Vec<String>, usize)>,
}

struct BindingOutcome {
    hit_test: bool,
    shadowed: bool,
    unresolved: Option<String>,
}

impl ModuleUseIndex {
    pub(super) fn resolve_test_path(
        &self,
        current_mod: &[String],
        segs: &[String],
    ) -> TestPathResolution {
        self.resolve_test(
            current_mod,
            segs,
            false,
            current_mod,
            &mut ResolveSeen::default(),
        )
    }

    fn resolve_test(
        &self,
        current_mod: &[String],
        segs: &[String],
        require_exported: bool,
        caller_mod: &[String],
        seen: &mut ResolveSeen,
    ) -> TestPathResolution {
        let Some((head, tail)) = segs.split_first() else {
            return TestPathResolution::NotTest;
        };
        if head == "self" {
            return self.resolve_test(current_mod, tail, require_exported, caller_mod, seen);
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
                    seen,
                )
            };
        }
        if head == "crate" {
            return self.resolve_test(&[], tail, false, caller_mod, seen);
        }
        let outcome =
            self.resolve_bindings(current_mod, head, tail, require_exported, caller_mod, seen);
        if outcome.hit_test {
            return TestPathResolution::Test;
        }
        if !tail.is_empty() {
            let mut child_mod = current_mod.to_vec();
            child_mod.push(head.clone());
            if self.modules.contains_key(&child_mod) {
                return self.resolve_test(&child_mod, tail, true, caller_mod, seen);
            }
            if self.unresolved_modules.contains(&child_mod) {
                return TestPathResolution::UnresolvedModule(child_mod.join("::"));
            }
        }
        let mut unresolved = outcome.unresolved;
        if !outcome.shadowed {
            match self.resolve_globs(current_mod, segs, require_exported, caller_mod, seen) {
                TestPathResolution::Test => return TestPathResolution::Test,
                TestPathResolution::UnresolvedModule(name) if unresolved.is_none() => {
                    unresolved = Some(name);
                }
                _ => {}
            }
            if !require_exported && known_test(segs) {
                return TestPathResolution::Test;
            }
        }
        unresolved.map_or(
            TestPathResolution::NotTest,
            TestPathResolution::UnresolvedModule,
        )
    }

    fn resolve_bindings(
        &self,
        current_mod: &[String],
        head: &String,
        tail: &[String],
        require_exported: bool,
        caller_mod: &[String],
        seen: &mut ResolveSeen,
    ) -> BindingOutcome {
        let mut out = BindingOutcome {
            hit_test: false,
            shadowed: false,
            unresolved: None,
        };
        let Some(alternatives) = self
            .modules
            .get(current_mod)
            .and_then(|scope| scope.bindings.get(head))
        else {
            return out;
        };
        for (index, (target, exported)) in alternatives.iter().enumerate() {
            // A local identity import changes nothing. Across a module boundary,
            // expanding a visible re-export turns the lookup into a local one.
            if !require_exported && target.as_slice() == std::slice::from_ref(head) {
                continue;
            }
            if !require_exported || *exported || caller_mod.starts_with(current_mod) {
                out.shadowed = true;
                if seen
                    .bindings
                    .insert((current_mod.to_vec(), head.clone(), index))
                {
                    let mut expanded = target.clone();
                    expanded.extend_from_slice(tail);
                    match self.resolve_test(current_mod, &expanded, false, caller_mod, seen) {
                        TestPathResolution::Test => {
                            out.hit_test = true;
                            return out;
                        }
                        TestPathResolution::UnresolvedModule(name) => out.unresolved = Some(name),
                        TestPathResolution::NotTest => {}
                    }
                }
            }
        }
        out
    }

    fn resolve_globs(
        &self,
        current_mod: &[String],
        segs: &[String],
        require_exported: bool,
        caller_mod: &[String],
        seen: &mut ResolveSeen,
    ) -> TestPathResolution {
        let Some(globs) = self.modules.get(current_mod).map(|scope| &scope.globs) else {
            return TestPathResolution::NotTest;
        };
        let mut unresolved = None;
        for (index, (prefix, exported)) in globs.iter().enumerate() {
            if require_exported && !*exported && !caller_mod.starts_with(current_mod) {
                continue;
            }
            if seen.active_globs.len() >= MAX_GLOB_DEPTH
                || !seen.active_globs.insert((current_mod.to_vec(), index))
            {
                continue;
            }
            let mut expanded = prefix.clone();
            expanded.extend_from_slice(segs);
            let res = self.resolve_test(current_mod, &expanded, false, caller_mod, seen);
            seen.active_globs.remove(&(current_mod.to_vec(), index));
            match res {
                TestPathResolution::Test => return TestPathResolution::Test,
                TestPathResolution::UnresolvedModule(name) if unresolved.is_none() => {
                    unresolved = Some(name);
                }
                _ => {}
            }
        }
        unresolved.map_or(
            TestPathResolution::NotTest,
            TestPathResolution::UnresolvedModule,
        )
    }
}
