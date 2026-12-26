use super::resolve::TargetPair;
use super::resolve_helpers::lookup_use;
use super::resolve_index::RustCallIndex;
use super::resolve_state::ResolveState;
use super::resolve_type_paths::TypeLookup;
use super::resolve_visibility::{ModuleLookup, ModuleLookupInput};
use super::types::ResolveScope;
use crate::codebase::dependencies::graph::ResolvedCallTarget;

impl RustCallIndex<'_> {
    /// A generic head blocks outer item lookup. Only a nearer binding in
    /// the type namespace can make this a concrete path.
    pub(super) fn generic_target(
        &self,
        scope: ResolveScope<'_>,
        segments: &[String],
        depth: usize,
    ) -> Option<TargetPair> {
        let parsed = self
            .files
            .get(scope.file)
            .filter(|p| !p.type_parameters.is_empty())?;
        let head = &segments[0];
        let mut block = Some(scope.block_id);
        let boundary = loop {
            let id = block?;
            block = parsed.block_parents[id];
            let Some(parameters) = parsed.type_parameters.get(&id) else {
                continue;
            };
            if parameters.module != scope.mod_path {
                return None;
            }
            if parameters.names.contains(head) {
                break id;
            }
        };
        let binding = self
            .uses_by_file
            .get(scope.file)
            .and_then(|index| lookup_use(parsed, index, scope.mod_path, scope.block_id, head));
        let levels = self.glob_levels(scope);
        let mut block = Some(scope.block_id);
        let mut state = ResolveState::default();
        while let Some(id) = block.filter(|id| *id != boundary) {
            block = parsed.block_parents[id];
            if parsed.inline_mods.iter().any(|(parent, name, child)| {
                parent == scope.mod_path && name == head && parsed.block_parents[*child] == Some(id)
            }) {
                return None;
            }
            if let Some(import) = binding.filter(|binding| binding.block_id == id) {
                if matches!(
                    self.expand_type_use(scope.file, import, &[], depth, &mut state),
                    TypeLookup::Found(_)
                ) {
                    return None;
                }
            }
            // Do not fall back to a module-level glob past the signature.
            let Some(level) = levels.iter().find(|level| level[0].0.block_id == id) else {
                continue;
            };
            let input = ModuleLookupInput {
                viewer: (scope.file, scope.mod_path),
                file: scope.file,
                mod_path: scope.mod_path,
                gated: true,
            };
            match state
                .glob_query(|state| self.lookup_in_globs(input, level, segments, depth, state))
            {
                ModuleLookup::Found(pair) => return Some(pair),
                ModuleLookup::Undecided(candidates) => {
                    return Some(self.undecided_target(scope.file, candidates))
                }
                ModuleLookup::Empty => {}
            }
        }
        Some((ResolvedCallTarget::Unknown, None))
    }
}
