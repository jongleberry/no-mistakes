use super::resolve::{RustCallIndex, TargetPair};
use super::resolve_state::ResolveState;
use super::resolve_visibility::{GlobGate, ModuleLookup, ModuleLookupInput};
use super::types::{ResolveScope, RustFileInvocations, RustUseBinding};
use crate::codebase::dependencies::graph::ResolvedCallTarget;
use crate::fx::{fx_map, FxHashMap};
use std::path::PathBuf;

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

impl RustCallIndex<'_> {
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
        let Some(parsed) = self.files.get(scope.file) else {
            return (ResolvedCallTarget::Unknown, None);
        };
        let Some(globs) = self.glob_uses_by_file.get(scope.file) else {
            return (ResolvedCallTarget::Unknown, None);
        };
        // Resolve one block level at a time, innermost first: in Rust an
        // inner glob shadows outer ones, so once a level cannot be decided
        // the call is `Unknown` no matter what an outer glob exports.
        let mut block = Some(scope.block_id);
        while let Some(id) = block {
            let level: Vec<&RustUseBinding> = globs
                .get(&id)
                .map(|bucket| {
                    bucket
                        .iter()
                        .copied()
                        .filter(|binding| binding.mod_path == scope.mod_path)
                        .collect()
                })
                .unwrap_or_default();
            if !level.is_empty() {
                match self.resolve_glob_level(scope, &level, segments, depth, state) {
                    GlobLevelOutcome::Settled(pair) => return pair,
                    GlobLevelOutcome::Undecided => {
                        return (ResolvedCallTarget::Unknown, None);
                    }
                    GlobLevelOutcome::Empty => {}
                }
            }
            block = parsed.block_parents.get(id).copied().flatten();
        }
        (ResolvedCallTarget::Unknown, None)
    }

    fn resolve_glob_level(
        &self,
        scope: ResolveScope<'_>,
        level: &[&RustUseBinding],
        segments: &[String],
        depth: usize,
        state: &mut ResolveState,
    ) -> GlobLevelOutcome {
        let mut matches: Vec<(PathBuf, String)> = Vec::new();
        let mut selected: Option<TargetPair> = None;
        let mut undecided = false;
        for binding in level {
            if !state.enter_use(binding) {
                undecided = true;
                continue;
            }
            let binding_scope = ResolveScope {
                file: scope.file,
                mod_path: &binding.mod_path,
                block_id: binding.block_id,
            };
            let target_module = self.resolve_module_path(
                binding_scope,
                &binding.segments,
                binding.absolute,
                depth - 1,
                state,
            );
            match target_module {
                None => {
                    // `use Enum::*` targets no module, but a proven enum glob
                    // is still decidable: it brings in only the variants.
                    match self.resolve_enum_variants(
                        binding_scope,
                        &binding.segments,
                        binding.absolute,
                        depth - 1,
                        state,
                    ) {
                        Some(variants) => {
                            if variants.iter().any(|variant| variant == &segments[0]) {
                                // The glob supplies the called variant itself:
                                // it shadows outer levels, but a variant has
                                // no callable body to link.
                                return GlobLevelOutcome::Settled((
                                    ResolvedCallTarget::Unknown,
                                    None,
                                ));
                            }
                            // Proven empty for this name: the binding
                            // contributes nothing and outer levels decide.
                        }
                        None => undecided = true,
                    }
                }
                Some((target_file, target_mod)) => {
                    let gate = GlobGate::UseSite {
                        file: scope.file,
                        mod_path: &binding.mod_path,
                    };
                    match self.lookup_in_module(
                        ModuleLookupInput {
                            origin: scope.file,
                            file: &target_file,
                            mod_path: &target_mod,
                            gate,
                        },
                        segments,
                        depth - 1,
                        state,
                    ) {
                        ModuleLookup::Found(candidate) => {
                            if let Some(repo) = candidate.1.clone() {
                                if !matches.contains(&repo) {
                                    matches.push(repo);
                                    if selected.is_none() {
                                        selected = Some(candidate);
                                    }
                                }
                            } else {
                                // A decided non-repository target (for example
                                // a named re-export of an external item) still
                                // shadows other candidates, but proves no edge.
                                undecided = true;
                            }
                        }
                        ModuleLookup::Undecided => undecided = true,
                        ModuleLookup::Empty => {}
                    }
                }
            }
            state.exit_use(binding);
        }
        // A single match at this level settles the name even when another
        // same-level glob cannot be decided; the undecided glob only blocks
        // resolution when nothing at this level provides the name.
        if matches.len() == 1 {
            return GlobLevelOutcome::Settled(
                selected.unwrap_or((ResolvedCallTarget::Unknown, None)),
            );
        }
        if !matches.is_empty() || undecided {
            return GlobLevelOutcome::Undecided;
        }
        GlobLevelOutcome::Empty
    }
}

pub(super) enum GlobLevelOutcome {
    Settled(TargetPair),
    Undecided,
    Empty,
}
