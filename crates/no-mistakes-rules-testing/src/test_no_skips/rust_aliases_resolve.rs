use super::rust_aliases::{
    is_builtin_non_test_attr, known_test, IncompleteResolution, ModuleUseIndex, TestPathResolution,
};
use super::rust_children::ModuleStep;
use std::collections::HashSet;

const MAX_GLOB_DEPTH: usize = 32;

#[derive(Default)]
pub(super) struct ResolveSeen {
    pub(super) bindings: HashSet<(Vec<ModuleStep>, String, usize)>,
    pub(super) active_globs: HashSet<(Vec<ModuleStep>, usize)>,
}

struct BindingOutcome {
    hit_test: bool,
    shadowed: bool,
    incomplete: Option<IncompleteResolution>,
}

impl ModuleUseIndex {
    pub(super) fn resolve_test_path(
        &self,
        current_mod: &[ModuleStep],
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

    pub(super) fn resolve_test(
        &self,
        current_mod: &[ModuleStep],
        segs: &[String],
        require_exported: bool,
        caller_mod: &[ModuleStep],
        seen: &mut ResolveSeen,
    ) -> TestPathResolution {
        let Some((head, tail)) = segs.split_first() else {
            return TestPathResolution::NotTest;
        };
        if let Some(reason) = self.missing_scope(head, current_mod) {
            return TestPathResolution::Incomplete(reason.clone());
        }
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
            if let Some(children) = self.children(current_mod, head, caller_mod) {
                let mut result = TestPathResolution::NotTest;
                for child in children {
                    let resolved = match child {
                        Ok(path) => self.resolve_test(&path, tail, true, caller_mod, seen),
                        Err(reason) => TestPathResolution::Incomplete(reason),
                    };
                    match resolved {
                        TestPathResolution::Test => return resolved,
                        TestPathResolution::Incomplete(_) => result = resolved,
                        TestPathResolution::NotTest => {}
                    }
                }
                return result;
            }
        }
        let mut incomplete = outcome.incomplete;
        if !outcome.shadowed {
            if !require_exported && is_builtin_non_test_attr(segs) {
                return incomplete
                    .map_or(TestPathResolution::NotTest, TestPathResolution::Incomplete);
            }
            match self.resolve_globs(current_mod, segs, require_exported, caller_mod, seen) {
                TestPathResolution::Test => return TestPathResolution::Test,
                TestPathResolution::Incomplete(reason) if incomplete.is_none() => {
                    incomplete = Some(reason);
                }
                _ => {}
            }
            if !require_exported && known_test(segs) {
                return TestPathResolution::Test;
            }
        }
        incomplete.map_or(TestPathResolution::NotTest, TestPathResolution::Incomplete)
    }

    fn resolve_bindings(
        &self,
        current_mod: &[ModuleStep],
        head: &String,
        tail: &[String],
        require_exported: bool,
        caller_mod: &[ModuleStep],
        seen: &mut ResolveSeen,
    ) -> BindingOutcome {
        let mut out = BindingOutcome {
            hit_test: false,
            shadowed: false,
            incomplete: None,
        };
        let Some(alternatives) = self
            .modules
            .get(current_mod)
            .and_then(|scope| scope.bindings.get(head))
        else {
            return out;
        };
        for (index, (target, exported)) in alternatives.iter().enumerate() {
            // Only a re-export changes the scope of an identity import.
            if !require_exported && target.as_slice() == std::slice::from_ref(head) {
                continue;
            }
            if !require_exported || *exported || caller_mod.starts_with(current_mod) {
                out.shadowed = true;
                let key = (current_mod.to_vec(), head.clone(), index);
                if seen.bindings.insert(key.clone()) {
                    let mut expanded = target.clone();
                    expanded.extend_from_slice(tail);
                    let res = self.resolve_test(current_mod, &expanded, false, caller_mod, seen);
                    seen.bindings.remove(&key);
                    match res {
                        TestPathResolution::Test => {
                            out.hit_test = true;
                            return out;
                        }
                        TestPathResolution::Incomplete(reason) if out.incomplete.is_none() => {
                            out.incomplete = Some(reason);
                        }
                        _ => {}
                    }
                }
            }
        }
        out
    }

    fn resolve_globs(
        &self,
        current_mod: &[ModuleStep],
        segs: &[String],
        require_exported: bool,
        caller_mod: &[ModuleStep],
        seen: &mut ResolveSeen,
    ) -> TestPathResolution {
        let Some(globs) = self.modules.get(current_mod).map(|scope| &scope.globs) else {
            return TestPathResolution::NotTest;
        };
        let mut incomplete = None;
        for (index, (prefix, exported)) in globs.iter().enumerate() {
            if require_exported && !*exported && !caller_mod.starts_with(current_mod) {
                continue;
            }
            let key = (current_mod.to_vec(), index);
            if seen.active_globs.contains(&key) {
                continue;
            }
            if seen.active_globs.len() >= MAX_GLOB_DEPTH {
                incomplete.get_or_insert(IncompleteResolution::GlobDepthLimit(MAX_GLOB_DEPTH));
                continue;
            }
            seen.active_globs.insert(key.clone());
            let res = self.eval_glob_targets(current_mod, prefix, segs, caller_mod, seen);
            seen.active_globs.remove(&key);
            match res {
                TestPathResolution::Test => return TestPathResolution::Test,
                TestPathResolution::Incomplete(reason) => {
                    incomplete.get_or_insert(reason);
                }
                TestPathResolution::NotTest => {}
            }
        }
        incomplete.map_or(TestPathResolution::NotTest, TestPathResolution::Incomplete)
    }
}
