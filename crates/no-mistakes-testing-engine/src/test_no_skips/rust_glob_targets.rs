use super::rust_aliases::{
    known_external_glob_prefix, known_test, IncompleteResolution, ModuleUseIndex,
    TestPathResolution,
};
use super::rust_aliases_resolve::ResolveSeen;
use super::rust_children::ModuleStep;
use std::collections::HashSet;

pub(super) enum GlobTarget {
    LocalModule(Vec<ModuleStep>),
    External(Vec<String>),
    Incomplete(IncompleteResolution),
}

struct GlobTargetCtx<'a> {
    caller_mod: &'a [ModuleStep],
    seen: &'a mut ResolveSeen,
    visited_prefix_globs: &'a mut HashSet<(Vec<ModuleStep>, usize)>,
}

impl ModuleUseIndex {
    pub(super) fn eval_glob_targets(
        &self,
        current_mod: &[ModuleStep],
        prefix: &[String],
        segs: &[String],
        caller_mod: &[ModuleStep],
        seen: &mut ResolveSeen,
    ) -> TestPathResolution {
        let mut incomplete = None;
        for target in self.resolve_glob_targets(current_mod, prefix, caller_mod, seen) {
            match target {
                GlobTarget::LocalModule(target_mod) => {
                    match self.resolve_test(&target_mod, segs, true, caller_mod, seen) {
                        TestPathResolution::Test => return TestPathResolution::Test,
                        TestPathResolution::Incomplete(reason) => {
                            incomplete.get_or_insert(reason);
                        }
                        TestPathResolution::NotTest => {}
                    }
                }
                GlobTarget::External(mut ext) => {
                    let ext_label = (!known_external_glob_prefix(&ext)).then(|| ext.join("::"));
                    ext.extend_from_slice(segs);
                    if known_test(&ext) {
                        return TestPathResolution::Test;
                    }
                    if let Some(label) = ext_label {
                        incomplete.get_or_insert(IncompleteResolution::ExternalGlob(label));
                    }
                }
                GlobTarget::Incomplete(reason) => {
                    incomplete.get_or_insert(reason);
                }
            }
        }
        incomplete.map_or(TestPathResolution::NotTest, TestPathResolution::Incomplete)
    }

    pub(super) fn resolve_glob_targets(
        &self,
        current_mod: &[ModuleStep],
        prefix: &[String],
        caller_mod: &[ModuleStep],
        seen: &mut ResolveSeen,
    ) -> Vec<GlobTarget> {
        let mut out = Vec::new();
        let mut ctx = GlobTargetCtx {
            caller_mod,
            seen,
            visited_prefix_globs: &mut HashSet::new(),
        };
        self.collect_glob_targets(current_mod, prefix, false, &mut ctx, &mut out);
        out
    }

    fn collect_glob_targets(
        &self,
        current_mod: &[ModuleStep],
        prefix: &[String],
        require_exported: bool,
        ctx: &mut GlobTargetCtx<'_>,
        out: &mut Vec<GlobTarget>,
    ) {
        let Some((head, tail)) = prefix.split_first() else {
            out.push(GlobTarget::LocalModule(current_mod.to_vec()));
            return;
        };
        if let Some(reason) = self.missing_scope(head, current_mod) {
            out.push(GlobTarget::Incomplete(reason.clone()));
            return;
        }
        match head.as_str() {
            "self" => {
                return self.collect_glob_targets(current_mod, tail, require_exported, ctx, out)
            }
            "super" => {
                if let Some(parent) = current_mod.len().checked_sub(1) {
                    self.collect_glob_targets(&current_mod[..parent], tail, false, ctx, out);
                }
                return;
            }
            "crate" => return self.collect_glob_targets(&[], tail, false, ctx, out),
            _ => {}
        }
        if self.expand_glob_bindings(current_mod, head, tail, require_exported, ctx, out) {
            return;
        }
        if let Some(children) = self.children(current_mod, head, ctx.caller_mod) {
            for child in children {
                match child {
                    Ok(path) => self.collect_glob_targets(&path, tail, true, ctx, out),
                    Err(reason) => out.push(GlobTarget::Incomplete(reason)),
                }
            }
            return;
        }
        let before = out.len();
        self.expand_prefix_globs(current_mod, prefix, require_exported, ctx, out);
        if out.len() == before && !require_exported {
            out.push(GlobTarget::External(prefix.to_vec()));
        }
    }

    fn expand_glob_bindings(
        &self,
        current_mod: &[ModuleStep],
        head: &String,
        tail: &[String],
        require_exported: bool,
        ctx: &mut GlobTargetCtx<'_>,
        out: &mut Vec<GlobTarget>,
    ) -> bool {
        let Some(alternatives) = self
            .modules
            .get(current_mod)
            .and_then(|scope| scope.bindings.get(head))
        else {
            return false;
        };
        let mut shadowed = false;
        for (index, (target, exported)) in alternatives.iter().enumerate() {
            if !require_exported && target.as_slice() == std::slice::from_ref(head) {
                continue;
            }
            if !require_exported || *exported || ctx.caller_mod.starts_with(current_mod) {
                shadowed = true;
                let key = (current_mod.to_vec(), head.clone(), index);
                if ctx.seen.bindings.insert(key.clone()) {
                    let mut expanded = target.clone();
                    expanded.extend_from_slice(tail);
                    self.collect_glob_targets(current_mod, &expanded, false, ctx, out);
                    ctx.seen.bindings.remove(&key);
                }
            }
        }
        shadowed
    }

    fn expand_prefix_globs(
        &self,
        current_mod: &[ModuleStep],
        prefix: &[String],
        require_exported: bool,
        ctx: &mut GlobTargetCtx<'_>,
        out: &mut Vec<GlobTarget>,
    ) {
        let Some(globs) = self.modules.get(current_mod).map(|scope| &scope.globs) else {
            return;
        };
        for (index, (glob_prefix, exported)) in globs.iter().enumerate() {
            if require_exported && !*exported && !ctx.caller_mod.starts_with(current_mod) {
                continue;
            }
            let key = (current_mod.to_vec(), index);
            if ctx.seen.active_globs.contains(&key) || !ctx.visited_prefix_globs.insert(key) {
                continue;
            }
            let mut nested = Vec::new();
            self.collect_glob_targets(current_mod, glob_prefix, false, ctx, &mut nested);
            for target in nested {
                match target {
                    GlobTarget::LocalModule(target_mod) => {
                        self.collect_glob_targets(&target_mod, prefix, true, ctx, out);
                    }
                    GlobTarget::External(mut ext)
                        if require_exported && !known_external_glob_prefix(&ext) =>
                    {
                        ext.extend_from_slice(prefix);
                        out.push(GlobTarget::External(ext));
                    }
                    GlobTarget::Incomplete(reason) if require_exported => {
                        out.push(GlobTarget::Incomplete(reason));
                    }
                    GlobTarget::External(_) | GlobTarget::Incomplete(_) => {}
                }
            }
        }
    }
}
