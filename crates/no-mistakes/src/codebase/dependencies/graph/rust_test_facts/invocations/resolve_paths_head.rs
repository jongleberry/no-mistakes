use super::resolve::TargetPair;
use super::resolve_helpers::{lookup_use, match_decl, RustDeclLookup};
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
    /// A body import can hide a signature parameter only in the type namespace.
    pub(super) fn generic_head(&self, scope: ResolveScope<'_>, head: &str, depth: usize) -> bool {
        let Some(parsed) = self
            .files
            .get(scope.file)
            .filter(|p| !p.type_parameters.is_empty())
        else {
            return false;
        };
        let mut block = Some(scope.block_id);
        while let Some(id) = block {
            block = parsed.block_parents[id];
            if !parsed
                .type_parameters
                .get(&id)
                .is_some_and(|names| names.iter().any(|n| n == head))
            {
                continue;
            }
            // Lookup only returns ancestors. Parents are allocated first,
            // so a larger block id means the import is nearer the call.
            let binding = self
                .uses_by_file
                .get(scope.file)
                .and_then(|index| lookup_use(parsed, index, scope.mod_path, scope.block_id, head));
            return !binding.is_some_and(|binding| {
                binding.block_id > id
                    && matches!(
                        self.expand_type_use(
                            scope.file,
                            binding,
                            &[],
                            depth,
                            &mut ResolveState::default()
                        ),
                        TypeLookup::Found(_)
                    )
            });
        }
        false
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
            TypeLookup::Missing | TypeLookup::External => HeadExpansion::Skip,
            TypeLookup::Undecided => HeadExpansion::Undecided,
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
