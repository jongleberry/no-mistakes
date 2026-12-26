use super::resolve_globs::VisibleGlob;
use super::resolve_index::RustCallIndex;
use super::resolve_state::ResolveState;
use super::resolve_type_paths::{TypeLookup, TypeTarget};
use super::resolve_visibility::{ModuleLookupInput, RustVisibilityCheck};
use super::types::{ResolveScope, RustFileInvocations, RustUseBinding};
use crate::fx::{fx_map, FxHashMap};
use std::path::Path;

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

type PendingGlob<'a> = (&'a Path, &'a RustUseBinding);

impl<'a> RustCallIndex<'a> {
    /// Resolve what every glob import names. The path of a glob can start at a
    /// name that another glob brings in, so this repeats until nothing new
    /// resolves. Each round reads only the results of the rounds before it,
    /// which makes the order of the files irrelevant.
    pub(super) fn resolve_glob_targets(&mut self) {
        let mut pending: Vec<PendingGlob<'_>> = self
            .files
            .iter()
            .flat_map(|(file, parsed)| parsed.uses.iter().map(move |u| (file.as_path(), u)))
            .filter(|(_, binding)| binding.is_glob)
            .collect();
        loop {
            let before = pending.len();
            for (glob, target) in self.targets_of(&pending, false) {
                self.glob_targets.insert(glob, target);
            }
            pending.retain(|(_, b)| !self.glob_targets.contains_key(&std::ptr::from_ref(*b)));
            if pending.len() == before {
                self.resolve_waiting_globs(&pending);
                pending.retain(|(_, b)| !self.glob_targets.contains_key(&std::ptr::from_ref(*b)));
                if pending.len() == before {
                    return;
                }
            }
        }
    }

    /// Resolve globs that wait for each other. In `use Color::*; use Shape::*;`
    /// each one could bring in the head of the other. Assume that they do not,
    /// then keep only the targets that hold with all the others in place.
    fn resolve_waiting_globs(&mut self, pending: &[PendingGlob<'_>]) {
        let assumed = self.targets_of(pending, true);
        self.glob_targets.extend(assumed);
        let mut waiting: Vec<PendingGlob<'_>> = pending.to_vec();
        loop {
            waiting.retain(|(_, b)| self.glob_targets.contains_key(&std::ptr::from_ref(*b)));
            let proven = self.targets_of(&waiting, false);
            let refuted: Vec<*const RustUseBinding> = waiting
                .iter()
                .map(|(_, binding)| std::ptr::from_ref(*binding))
                .filter(|glob| proven.get(glob) != self.glob_targets.get(glob))
                .collect();
            if refuted.is_empty() {
                return;
            }
            for glob in refuted {
                self.glob_targets.remove(&glob);
            }
        }
    }

    fn targets_of(
        &self,
        globs: &[PendingGlob<'_>],
        assume_unrelated: bool,
    ) -> FxHashMap<*const RustUseBinding, TypeTarget> {
        let mut targets = fx_map();
        for (file, binding) in globs {
            let scope = ResolveScope {
                file,
                mod_path: &binding.mod_path,
                block_id: binding.block_id,
            };
            let mut state = ResolveState::for_glob(binding, assume_unrelated);
            let (segments, absolute) = (&binding.segments, binding.absolute);
            if let TypeLookup::Found(target) =
                self.resolve_type_path(scope, segments, absolute, 16, &mut state)
            {
                targets.insert(std::ptr::from_ref(*binding), target);
            }
        }
        targets
    }

    /// Look a module or a type up in the globs of one level.
    pub(super) fn type_in_globs(
        &self,
        input: ModuleLookupInput<'_>,
        level: &[VisibleGlob<'_>],
        name: &String,
        depth: usize,
        state: &mut ResolveState,
    ) -> TypeLookup {
        if depth == 0 {
            return TypeLookup::Undecided;
        }
        let mut found: Option<TypeTarget> = None;
        let mut undecided = false;
        for (binding, check) in level {
            if state.is_active(binding) || !state.first_read(binding, name) {
                continue;
            }
            let outcome = match self.glob_targets.get(&std::ptr::from_ref(*binding)) {
                Some(TypeTarget::Modules(modules)) => {
                    let target = ModuleLookupInput {
                        gated: true,
                        ..input
                    };
                    self.agreed_type(target, modules, std::slice::from_ref(name), depth, state)
                }
                Some(TypeTarget::Enum(_)) => TypeLookup::Missing,
                None if state.assume_unrelated => TypeLookup::Missing,
                Some(TypeTarget::Item) | None => TypeLookup::Undecided,
            };
            match outcome {
                TypeLookup::Found(target) if *check == RustVisibilityCheck::Visible => {
                    if found.as_ref().is_some_and(|other| *other != target) {
                        return TypeLookup::Undecided;
                    }
                    found = Some(target);
                }
                TypeLookup::Missing => {}
                TypeLookup::Found(_) | TypeLookup::External | TypeLookup::Undecided => {
                    undecided = true;
                }
            }
        }
        match found {
            Some(target) => TypeLookup::Found(target),
            None if undecided => TypeLookup::Undecided,
            None => TypeLookup::Missing,
        }
    }

    /// The glob imports of one module block that the viewer can see through.
    pub(super) fn block_globs(
        &self,
        input: ModuleLookupInput<'_>,
        block: usize,
    ) -> Vec<VisibleGlob<'a>> {
        let Some(globs) = self.glob_uses_by_file.get(input.file) else {
            return Vec::new();
        };
        globs
            .get(&block)
            .into_iter()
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

    /// The glob imports of a module that the viewer can see through.
    pub(super) fn module_globs(&self, input: ModuleLookupInput<'_>) -> Vec<VisibleGlob<'a>> {
        let Some(parsed) = self.files.get(input.file) else {
            return Vec::new();
        };
        self.module_blocks(parsed, input.mod_path)
            .into_iter()
            .flat_map(|block| self.block_globs(input, block))
            .collect()
    }
}
