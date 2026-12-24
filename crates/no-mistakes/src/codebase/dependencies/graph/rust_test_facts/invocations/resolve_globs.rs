use super::resolve::TargetPair;
use super::resolve_index::RustCallIndex;
use super::resolve_state::ResolveState;
use super::resolve_target::{same_target, RepoTarget};
use super::resolve_type_paths::TypeTarget;
use super::resolve_visibility::{ModuleLookup, ModuleLookupInput, RustVisibilityCheck};
use super::types::{ResolveScope, RustFileInvocations, RustUseBinding};
use crate::codebase::dependencies::graph::ResolvedCallTarget;
use crate::fx::{fx_map, FxHashMap};

pub(super) type GlobUseIndex<'a> = FxHashMap<usize, Vec<&'a RustUseBinding>>;

pub(super) fn build_glob_use_index(parsed: &RustFileInvocations) -> GlobUseIndex<'_> {
    let mut by_block = fx_map();
    for binding in parsed.uses.iter().filter(|u| u.is_glob) {
        by_block
            .entry(binding.block_id)
            .or_insert_with(Vec::new)
            .push(binding);
    }
    by_block
}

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

    /// The glob imports of a module that the viewer can see through.
    pub(super) fn module_globs(&self, input: ModuleLookupInput<'_>) -> Vec<VisibleGlob<'a>> {
        let (Some(parsed), Some(globs)) = (
            self.files.get(input.file),
            self.glob_uses_by_file.get(input.file),
        ) else {
            return Vec::new();
        };
        self.module_blocks(parsed, input.mod_path)
            .iter()
            .filter_map(|block| globs.get(block))
            .flatten()
            .filter(|binding| binding.mod_path == input.mod_path)
            .map(|binding| {
                let owner = (input.file, input.mod_path);
                let check = self.visible_from(input.viewer, owner, &binding.visibility);
                (*binding, check)
            })
            .filter(|(_, check)| *check != RustVisibilityCheck::Hidden)
            .collect()
    }

    /// Resolve a call through the globs around it. An inner glob shadows an
    /// outer one, so the first level that provides the name answers. When a
    /// level cannot be decided, no outer level is proven to answer: the outer
    /// functions are then only possible targets.
    pub(super) fn resolve_through_globs(
        &self,
        scope: ResolveScope<'_>,
        segments: &[String],
        depth: usize,
        state: &mut ResolveState,
    ) -> TargetPair {
        if depth == 0 || segments.is_empty() {
            return (ResolvedCallTarget::Unknown, None);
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
                    ModuleLookup::Found(pair) if !undecided => return pair,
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
            self.undecided_target(scope.file, possible)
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
                Some(TypeTarget::Module((file, mod_path))) => {
                    let target = ModuleLookupInput {
                        file,
                        mod_path,
                        gated: true,
                        ..input
                    };
                    self.lookup_in_module(target, segments, depth - 1, state)
                }
                // `use Enum::*` brings in the variants and nothing else. A
                // variant shadows outer names, but it has no body to link.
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
        // Rust rejects two different imports of a name it uses, so one match
        // settles the level, also beside a glob that cannot be decided.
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
