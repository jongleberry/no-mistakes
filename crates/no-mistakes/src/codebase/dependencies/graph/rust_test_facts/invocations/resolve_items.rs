use super::resolve::TargetPair;
use super::resolve_helpers::{match_decl, RustDeclLookup};
use super::resolve_index::{Module, RustCallIndex};
use super::resolve_state::ResolveState;
use super::resolve_target::named_functions;
use super::resolve_visibility::{ModuleLookup, ModuleLookupInput, RustVisibilityCheck};
use super::types::{ResolveScope, RustUseBinding};
use crate::codebase::dependencies::graph::ResolvedCallTarget;
use std::path::Path;

impl RustCallIndex<'_> {
    pub(super) fn lookup_in_module(
        &self,
        input: ModuleLookupInput<'_>,
        segments: &[String],
        depth: usize,
        state: &mut ResolveState,
    ) -> ModuleLookup {
        if depth == 0 {
            return ModuleLookup::Undecided(Vec::new());
        }
        let mut current: Module = (input.file.to_path_buf(), input.mod_path.to_vec());
        for (idx, name) in segments.iter().enumerate() {
            // The last segment names a function, and a module of the same name
            // does not shadow it.
            if idx + 1 < segments.len() {
                if let Some(child) = self.child_module(&current.0, &current.1, name) {
                    current = child;
                    continue;
                }
            }
            let here = ModuleLookupInput {
                file: &current.0,
                mod_path: &current.1,
                ..input
            };
            return self.lookup_item(here, &segments[idx..], depth, state);
        }
        ModuleLookup::Undecided(Vec::new())
    }

    /// Look up a function, or a type and its method, that the module declares
    /// or imports.
    fn lookup_item(
        &self,
        input: ModuleLookupInput<'_>,
        segments: &[String],
        depth: usize,
        state: &mut ResolveState,
    ) -> ModuleLookup {
        let Some(parsed) = self.files.get(input.file) else {
            return ModuleLookup::Undecided(Vec::new());
        };
        let mut declared = parsed
            .types
            .iter()
            .any(|(m, n, _)| m == input.mod_path && *n == segments[0]);
        match match_decl(parsed, input.mod_path, segments) {
            RustDeclLookup::Found(decl) => {
                let scope = decl.canonical_scope.as_str();
                match self.decl_visibility(input, parsed, decl) {
                    RustVisibilityCheck::Visible => {
                        let origin = input.viewer.0;
                        let target = self.make_repo_target(origin, input.file, scope);
                        return ModuleLookup::Found(target);
                    }
                    RustVisibilityCheck::Undecided => {
                        let candidate = (input.file.to_path_buf(), scope.to_string());
                        return ModuleLookup::Undecided(vec![candidate]);
                    }
                    RustVisibilityCheck::Hidden => declared = true,
                }
            }
            RustDeclLookup::Ambiguous(decls) => {
                let candidates = decls
                    .iter()
                    .map(|d| (input.file.to_path_buf(), d.canonical_scope.clone()));
                return ModuleLookup::Undecided(candidates.collect());
            }
            RustDeclLookup::NotFound => {}
        }
        if let Some((binding, check)) = self.module_use(input, &segments[0]) {
            if check == RustVisibilityCheck::Hidden {
                return ModuleLookup::Empty;
            }
            if !state.enter_use(binding) {
                return ModuleLookup::Undecided(Vec::new());
            }
            let result = self.expand_use(input.file, binding, &segments[1..], depth, state);
            state.exit_use(binding);
            let lookup = match result {
                (ResolvedCallTarget::Unknown | ResolvedCallTarget::Alternatives(_), None) => {
                    ModuleLookup::Undecided(named_functions(&result))
                }
                _ => ModuleLookup::Found(result),
            };
            return match check {
                RustVisibilityCheck::Visible => lookup,
                _ => lookup.doubted(),
            };
        }
        if declared {
            // An item of the module shadows what its globs bring in.
            return ModuleLookup::Empty;
        }
        self.lookup_in_globs(input, &self.module_globs(input), segments, depth, state)
    }

    pub(super) fn expand_use(
        &self,
        file: &Path,
        binding: &RustUseBinding,
        rest: &[String],
        depth: usize,
        state: &mut ResolveState,
    ) -> TargetPair {
        let mut expanded = binding.segments.clone();
        expanded.extend_from_slice(rest);
        let scope = ResolveScope {
            file,
            mod_path: &binding.mod_path,
            block_id: binding.block_id,
        };
        self.resolve_path_inner(scope, &expanded, binding.absolute, depth - 1, state)
    }
}
