use super::resolve::TargetPair;
use super::resolve_helpers::{
    decide_use_head, lookup_use, match_decl, RustDeclLookup, UseHeadDecision,
};
use super::resolve_index::RustCallIndex;
use super::resolve_state::ResolveState;
use super::resolve_target::{named_functions, same_target};
use super::resolve_type_paths::TypeLookup;
use super::resolve_visibility::ModuleLookupInput;
use super::types::{ResolveScope, RustUseBinding};
use crate::codebase::dependencies::graph::ResolvedCallTarget;
use std::path::Path;

pub(super) enum HeadExpansion {
    Expand,
    Skip,
    Undecided,
}

impl RustCallIndex<'_> {
    pub(super) fn resolve_use_head(
        &self,
        scope: ResolveScope<'_>,
        segments: &[String],
        depth: usize,
        state: &mut ResolveState,
    ) -> Option<TargetPair> {
        let (head, rest) = (&segments[0], &segments[1..]);
        let parsed = self.files.get(scope.file)?;
        let uses_idx = self.uses_by_file.get(scope.file)?;
        let binding = lookup_use(parsed, uses_idx, scope.mod_path, scope.block_id, head)?;
        let has_local_item = self.has_local_item(scope.file, parsed, scope.mod_path, head);
        match decide_use_head(binding, head, !rest.is_empty(), has_local_item) {
            UseHeadDecision::Collision => Some((ResolvedCallTarget::Unknown, None)),
            UseHeadDecision::PreferLocal => None,
            UseHeadDecision::Expand if !state.is_active(binding) => {
                match self.expands_head(scope.file, binding, rest, depth, state) {
                    HeadExpansion::Expand if state.enter_use(binding) => {
                        let result = self.expand_use(scope.file, binding, rest, depth, state);
                        state.exit_use(binding);
                        if matches!(result.0, ResolvedCallTarget::Unknown) {
                            return Some(self.imported_type_method(scope, binding, segments));
                        }
                        Some(result)
                    }
                    HeadExpansion::Skip => None,
                    HeadExpansion::Expand | HeadExpansion::Undecided => {
                        Some((ResolvedCallTarget::Unknown, None))
                    }
                }
            }
            UseHeadDecision::Expand => None,
        }
    }

    pub(super) fn resolve_type_use_head(
        &self,
        scope: ResolveScope<'_>,
        head: &str,
        rest: &[String],
        has_local_module: bool,
        depth: usize,
        state: &mut ResolveState,
    ) -> Option<TypeLookup> {
        let binding = self.use_around(scope, head)?;
        match decide_use_head(binding, head, true, has_local_module) {
            UseHeadDecision::Collision => Some(TypeLookup::Undecided),
            UseHeadDecision::PreferLocal => None,
            UseHeadDecision::Expand if !state.is_active(binding) => {
                match self.expands_head(scope.file, binding, rest, depth, state) {
                    HeadExpansion::Expand if state.enter_use(binding) => {
                        let result = self.expand_type_use(scope.file, binding, rest, depth, state);
                        state.exit_use(binding);
                        Some(result)
                    }
                    HeadExpansion::Skip => None,
                    HeadExpansion::Expand | HeadExpansion::Undecided => Some(TypeLookup::Undecided),
                }
            }
            UseHeadDecision::Expand => None,
        }
    }

    /// The method of an imported type, when this module has the `impl`.
    pub(super) fn imported_type_method(
        &self,
        scope: ResolveScope<'_>,
        binding: &RustUseBinding,
        segments: &[String],
    ) -> TargetPair {
        let here = ModuleLookupInput {
            viewer: (scope.file, scope.mod_path),
            file: scope.file,
            mod_path: scope.mod_path,
            gated: false,
        };
        let of_module = self
            .module_uses(here, &segments[0])
            .iter()
            .any(|(found, _)| std::ptr::eq(*found, binding));
        let decl = self
            .files
            .get(scope.file)
            .filter(|_| of_module && segments.len() == 2)
            .map(|parsed| match_decl(parsed, scope.mod_path, segments));
        match decl {
            Some(RustDeclLookup::Found(decl)) => {
                self.make_repo_target(scope.file, scope.file, &decl.canonical_scope)
            }
            _ => (ResolvedCallTarget::Unknown, None),
        }
    }

    /// Whether the import of a path head leads to the rest of the path. After
    /// `use x::x`, the head of `x::item` is the crate `x`, unless `x::x` is a
    /// module or a type: only those have a path below them.
    pub(super) fn expands_head(
        &self,
        file: &Path,
        binding: &RustUseBinding,
        rest: &[String],
        depth: usize,
        state: &mut ResolveState,
    ) -> HeadExpansion {
        let names_itself = binding.segments.len() > 1
            && binding.segments.first() == Some(&binding.alias)
            && !rest.is_empty();
        if !names_itself {
            return HeadExpansion::Expand;
        }
        let entered = state.enter_use(binding);
        let target = self.expand_type_use(file, binding, &[], depth, state);
        if entered {
            state.exit_use(binding);
        }
        match target {
            TypeLookup::Found(_) => HeadExpansion::Expand,
            TypeLookup::Missing => HeadExpansion::Skip,
            // Cargo identifies the external crate, but cannot tell us whether
            // its same-named export occupies the type namespace.
            TypeLookup::External | TypeLookup::Undecided => HeadExpansion::Undecided,
        }
    }

    pub(super) fn agreed_target(&self, origin: &Path, mut results: Vec<TargetPair>) -> TargetPair {
        let agreed = results
            .windows(2)
            .all(|pair| same_target(&pair[0], &pair[1]));
        if agreed {
            return results.pop().unwrap_or((ResolvedCallTarget::Unknown, None));
        }
        let candidates = results.iter().flat_map(named_functions).collect();
        self.undecided_target(origin, candidates)
    }
}
