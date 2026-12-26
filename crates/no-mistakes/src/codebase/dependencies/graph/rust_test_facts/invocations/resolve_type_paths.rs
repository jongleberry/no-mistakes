use super::resolve_cargo_deps::CrateDepTarget;
use super::resolve_helpers::lookup_use;
use super::resolve_index::{Module, RustCallIndex};
use super::resolve_state::ResolveState;
use super::resolve_type_modules::merge_type_lookups;
use super::resolve_visibility::ModuleLookupInput;
use super::types::{ResolveScope, RustUseBinding};
use std::path::Path;

/// What a path names in the namespace of modules and types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum TypeTarget {
    /// One or more modules (`#[cfg]` alternatives share a module name).
    Modules(Vec<Module>),
    /// An enum, with the names of its variants.
    Enum(Vec<String>),
    /// Another type or a trait.
    Item,
}

pub(super) enum TypeLookup {
    Found(TypeTarget),
    /// Nothing the repository shows has this name here.
    Missing,
    /// Names a declared external/registry or stdlib crate.
    External,
    Undecided,
}

impl RustCallIndex<'_> {
    /// Resolve a path to a module or a type, as `use path::*` reads it.
    pub(super) fn resolve_type_path(
        &self,
        scope: ResolveScope<'_>,
        segments: &[String],
        absolute: bool,
        depth: usize,
        state: &mut ResolveState,
    ) -> TypeLookup {
        if depth == 0 {
            return TypeLookup::Undecided;
        }
        state.glob_query(|state| self.type_path_in(scope, segments, absolute, depth, state))
    }

    fn type_path_in(
        &self,
        scope: ResolveScope<'_>,
        segments: &[String],
        absolute: bool,
        depth: usize,
        state: &mut ResolveState,
    ) -> TypeLookup {
        let here = ModuleLookupInput {
            viewer: (scope.file, scope.mod_path),
            file: scope.file,
            mod_path: scope.mod_path,
            gated: false,
        };
        let Some((head, rest)) = segments.split_first() else {
            return self.type_in_module(here, segments, depth, state);
        };
        if !absolute {
            if matches!(head.as_str(), "self" | "super" | "crate") {
                let (anchors, suffix) =
                    self.resolve_anchors(scope.file, scope.mod_path, head, rest);
                return self.agreed_type(here, &anchors, suffix, depth, state);
            }
            let has_local_module = !self
                .child_modules(scope.file, scope.mod_path, head)
                .is_empty();
            if let Some(found) =
                self.resolve_type_use_head(scope, head, rest, has_local_module, depth, state)
            {
                return found;
            }
            let local_type = self.files.get(scope.file).is_some_and(|parsed| {
                parsed
                    .types
                    .iter()
                    .any(|(m, n, _)| m == scope.mod_path && n == head)
            });
            if has_local_module || local_type {
                return self.type_in_module(here, segments, depth, state);
            }
        }
        if !absolute {
            if let Some(found) = self.type_via_globs(scope, here, head, rest, depth, state) {
                return found;
            }
        }
        match self.lookup_crate_dep(scope.file, head) {
            Some(CrateDepTarget::Local(root)) => {
                self.agreed_type(here, &[(root, Vec::new())], rest, depth, state)
            }
            Some(CrateDepTarget::External(_)) => TypeLookup::External,
            Some(CrateDepTarget::Ambiguous(_)) => TypeLookup::Undecided,
            None if matches!(head.as_str(), "std" | "core" | "alloc" | "proc_macro") => {
                TypeLookup::External
            }
            None if absolute => TypeLookup::Undecided,
            None => TypeLookup::Missing,
        }
    }

    fn type_via_globs(
        &self,
        scope: ResolveScope<'_>,
        here: ModuleLookupInput<'_>,
        head: &String,
        rest: &[String],
        depth: usize,
        state: &mut ResolveState,
    ) -> Option<TypeLookup> {
        for level in self.glob_levels(scope) {
            match self.type_in_globs(here, &level, head, depth, state) {
                TypeLookup::Missing => {}
                TypeLookup::Found(TypeTarget::Modules(modules)) => {
                    return Some(self.agreed_type(here, &modules, rest, depth, state));
                }
                TypeLookup::Found(_) if !rest.is_empty() => return Some(TypeLookup::Undecided),
                TypeLookup::Found(target) => return Some(TypeLookup::Found(target)),
                TypeLookup::External | TypeLookup::Undecided => return Some(TypeLookup::Undecided),
            }
        }
        None
    }

    pub(super) fn use_around(
        &self,
        scope: ResolveScope<'_>,
        name: &str,
    ) -> Option<&RustUseBinding> {
        let parsed = self.files.get(scope.file)?;
        let uses = self.uses_by_file.get(scope.file)?;
        lookup_use(parsed, uses, scope.mod_path, scope.block_id, name)
    }

    pub(super) fn expand_type_use(
        &self,
        file: &Path,
        binding: &RustUseBinding,
        rest: &[String],
        depth: usize,
        state: &mut ResolveState,
    ) -> TypeLookup {
        let mut expanded = binding.segments.clone();
        expanded.extend_from_slice(rest);
        let scope = ResolveScope {
            file,
            mod_path: &binding.mod_path,
            block_id: binding.block_id,
        };
        self.resolve_type_path(scope, &expanded, binding.absolute, depth - 1, state)
    }

    /// Resolve the rest of a path from each module it can start at, merging
    /// module alternatives and giving each anchor its own glob read set.
    pub(super) fn agreed_type(
        &self,
        input: ModuleLookupInput<'_>,
        anchors: &[Module],
        segments: &[String],
        depth: usize,
        state: &mut ResolveState,
    ) -> TypeLookup {
        if let [(file, mod_path)] = anchors {
            let from_anchor = ModuleLookupInput {
                file,
                mod_path,
                ..input
            };
            return self.type_in_module(from_anchor, segments, depth - 1, state);
        }
        if anchors.is_empty() {
            return TypeLookup::Undecided;
        }
        let lookups = anchors
            .iter()
            .map(|(file, mod_path)| {
                let from_anchor = ModuleLookupInput {
                    file,
                    mod_path,
                    ..input
                };
                state.glob_branch(|state| {
                    self.type_in_module(from_anchor, segments, depth - 1, state)
                })
            })
            .collect();
        merge_type_lookups(lookups)
    }
}
