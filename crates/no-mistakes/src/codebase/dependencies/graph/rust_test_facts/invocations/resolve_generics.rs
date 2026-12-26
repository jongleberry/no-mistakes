use super::resolve_helpers::lookup_use;
use super::resolve_index::RustCallIndex;
use super::resolve_state::ResolveState;
use super::resolve_type_paths::TypeLookup;
use super::types::ResolveScope;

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
            let Some(parameters) = parsed.type_parameters.get(&id) else {
                continue;
            };
            // Inline modules retain their parent block for module navigation,
            // but cannot capture that parent's generic parameters.
            if parameters.module != scope.mod_path {
                return false;
            }
            if !parameters.names.iter().any(|n| n == head) {
                continue;
            }
            // Only modules declared between this call and the parameter
            // can shadow it. A sibling block may declare the same name.
            let mut inner = Some(scope.block_id);
            while let Some(owner) = inner.filter(|owner| *owner != id) {
                if parsed.inline_mods.iter().any(|(parent, name, child)| {
                    parent == scope.mod_path
                        && name == head
                        && parsed.block_parents[*child] == Some(owner)
                }) {
                    return false;
                }
                inner = parsed.block_parents[owner];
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
}
