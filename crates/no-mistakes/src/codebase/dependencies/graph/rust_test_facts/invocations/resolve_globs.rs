use super::resolve::TargetPair;
use super::resolve_index::RustCallIndex;
use super::resolve_modules::merge_module_lookups;
use super::resolve_state::ResolveState;
use super::resolve_target::{same_target, RepoTarget};
use super::resolve_type_paths::TypeTarget;
use super::resolve_visibility::{ModuleLookup, ModuleLookupInput, RustVisibilityCheck};
use super::types::{ResolveScope, RustUseBinding};
use crate::codebase::dependencies::graph::ResolvedCallTarget;

/// A glob import, and whether the viewer can see the names it brings in.
pub(super) type VisibleGlob<'a> = (&'a RustUseBinding, RustVisibilityCheck);

impl<'a> RustCallIndex<'a> {
    /// The glob imports around a call, one list per block, innermost first.
    pub(super) fn glob_levels(&self, scope: ResolveScope<'_>) -> Vec<Vec<VisibleGlob<'a>>> {
        let (Some(parsed), Some(globs)) = (
            self.files.get(scope.file),
            self.glob_uses_by_file.get(scope.file),
        ) else {
            return Vec::new();
        };
        let mut levels = Vec::new();
        let mut block = Some(scope.block_id);
        while let Some(id) = block {
            let level: Vec<VisibleGlob<'a>> = globs
                .get(&id)
                .into_iter()
                .flatten()
                .filter(|binding| binding.mod_path == scope.mod_path)
                .map(|binding| (*binding, RustVisibilityCheck::Visible))
                .collect();
            if !level.is_empty() {
                levels.push(level);
            }
            block = parsed.block_parents.get(id).copied().flatten();
        }
        levels
    }

    /// Resolve a call through the globs around it. An inner glob shadows an
    /// outer one, so the first level that provides the name answers. When a
    /// level cannot be decided, no outer level is proven to answer: the outer
    /// functions are then only possible targets.
    pub(super) fn lookup_through_globs(
        &self,
        scope: ResolveScope<'_>,
        segments: &[String],
        depth: usize,
        state: &mut ResolveState,
    ) -> ModuleLookup {
        if depth == 0 || segments.is_empty() {
            return ModuleLookup::Empty;
        }
        let input = ModuleLookupInput {
            viewer: (scope.file, scope.mod_path),
            file: scope.file,
            mod_path: scope.mod_path,
            gated: true,
        };
        state.glob_query(|state| {
            let mut undecided = false;
            let mut possible: Vec<RepoTarget> = Vec::new();
            for level in self.glob_levels(scope) {
                match self.lookup_in_globs(input, &level, segments, depth, state) {
                    ModuleLookup::Found(pair) if !undecided => return ModuleLookup::Found(pair),
                    ModuleLookup::Found(pair) => {
                        possible.extend(pair.1);
                        break;
                    }
                    ModuleLookup::Undecided(candidates) => {
                        undecided = true;
                        possible.extend(candidates);
                    }
                    ModuleLookup::Empty => {}
                }
            }
            if undecided {
                ModuleLookup::Undecided(possible)
            } else {
                ModuleLookup::Empty
            }
        })
    }

    /// Look a name up in the globs of one level.
    pub(super) fn lookup_in_globs(
        &self,
        input: ModuleLookupInput<'_>,
        level: &[VisibleGlob<'_>],
        segments: &[String],
        depth: usize,
        state: &mut ResolveState,
    ) -> ModuleLookup {
        if depth == 0 {
            return ModuleLookup::Undecided(Vec::new());
        }
        let mut found: Vec<TargetPair> = Vec::new();
        let mut undecided = false;
        let mut possible: Vec<RepoTarget> = Vec::new();
        for (binding, check) in level {
            if !state.first_read(binding, &segments[0]) {
                continue;
            }
            let outcome = match self.glob_targets.get(&std::ptr::from_ref(*binding)) {
                Some(TypeTarget::Modules(modules)) => match modules.as_slice() {
                    [(file, mod_path)] => {
                        let target = ModuleLookupInput {
                            file,
                            mod_path,
                            gated: true,
                            ..input
                        };
                        self.lookup_in_module(target, segments, depth - 1, state)
                    }
                    many => {
                        let lookups = many
                            .iter()
                            .map(|(file, mod_path)| {
                                let target = ModuleLookupInput {
                                    file,
                                    mod_path,
                                    gated: true,
                                    ..input
                                };
                                state.glob_branch(|state| {
                                    self.lookup_in_module(target, segments, depth - 1, state)
                                })
                            })
                            .collect();
                        merge_module_lookups(lookups)
                    }
                },
                Some(TypeTarget::Enum(variants)) if variants.contains(&segments[0]) => {
                    ModuleLookup::Found((ResolvedCallTarget::Unknown, None))
                }
                Some(TypeTarget::Enum(_)) => ModuleLookup::Empty,
                Some(TypeTarget::Item) | None => ModuleLookup::Undecided(Vec::new()),
            };
            let outcome = if *check == RustVisibilityCheck::Visible {
                outcome
            } else {
                outcome.doubted()
            };
            match outcome {
                ModuleLookup::Found(pair) => {
                    if !found.iter().any(|other| same_target(other, &pair)) {
                        found.push(pair);
                    }
                }
                ModuleLookup::Undecided(candidates) => {
                    undecided = true;
                    possible.extend(candidates);
                }
                ModuleLookup::Empty => {}
            }
        }
        if found.len() == 1 {
            return ModuleLookup::Found(found.remove(0));
        }
        if found.is_empty() && !undecided {
            return ModuleLookup::Empty;
        }
        possible.extend(found.into_iter().filter_map(|pair| pair.1));
        ModuleLookup::Undecided(possible)
    }
}
