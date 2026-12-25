use super::resolve::TargetPair;
use super::resolve_helpers::lookup_use;
use super::resolve_index::{Module, RustCallIndex};
use super::resolve_state::ResolveState;
use super::resolve_visibility::{ModuleLookupInput, RustVisibilityCheck};
use super::types::{ResolveScope, RustFileInvocations, RustUseBinding};
use std::path::Path;

impl<'a> RustCallIndex<'a> {
    /// The modules that `self`, `super` or `crate` can name here, and the path
    /// after it. A file that several modules declare has one per parent.
    pub(super) fn resolve_anchors<'s>(
        &self,
        file: &Path,
        mod_path: &[String],
        head: &str,
        rest: &'s [String],
    ) -> (Vec<Module>, &'s [String]) {
        match head {
            "self" => (vec![(file.to_path_buf(), mod_path.to_vec())], rest),
            "crate" => {
                let roots = self.file_crates.get(file).into_iter().flatten();
                (
                    roots.map(|(_, root)| (root.clone(), Vec::new())).collect(),
                    rest,
                )
            }
            _ => {
                let mut anchors = self.parent_modules(file, mod_path);
                let mut suffix = rest;
                while let Some((next, tail)) = suffix.split_first() {
                    if next != "super" {
                        break;
                    }
                    let mut above: Vec<Module> = anchors
                        .iter()
                        .flat_map(|(file, mod_path)| self.parent_modules(file, mod_path))
                        .collect();
                    above.sort();
                    above.dedup();
                    (anchors, suffix) = (above, tail);
                }
                (anchors, suffix)
            }
        }
    }

    pub(super) fn has_local_item(
        &self,
        file: &Path,
        parsed: &RustFileInvocations,
        mod_path: &[String],
        head: &str,
    ) -> bool {
        !self.child_modules(file, mod_path, head).is_empty()
            || parsed
                .types
                .iter()
                .any(|(m, n, _)| m == mod_path && n == head)
            || parsed.decls.iter().any(|d| {
                !d.is_local_fn && d.mod_path == mod_path && d.owner_type.is_none() && d.name == head
            })
    }

    /// The named import of a module, and whether the viewer can use it.
    pub(super) fn module_use(
        &self,
        input: ModuleLookupInput<'_>,
        name: &str,
    ) -> Option<(&'a RustUseBinding, RustVisibilityCheck)> {
        let parsed = self.files.get(input.file)?;
        let uses = self.uses_by_file.get(input.file)?;
        let binding = self
            .module_blocks(parsed, input.mod_path)
            .into_iter()
            .find_map(|block| lookup_use(parsed, uses, input.mod_path, block, name))?;
        let check = if input.gated {
            let owner = (input.file, input.mod_path);
            self.visible_from(input.viewer, owner, &binding.visibility)
        } else {
            RustVisibilityCheck::Visible
        };
        Some((binding, check))
    }

    /// Resolve a written path from a module.
    pub(super) fn resolve_in_module(
        &self,
        scope: ResolveScope<'_>,
        (file, mod_path): (&Path, &[String]),
        segments: &[String],
        depth: usize,
        state: &mut ResolveState,
    ) -> TargetPair {
        let input = ModuleLookupInput {
            viewer: (scope.file, scope.mod_path),
            file,
            mod_path,
            gated: false,
        };
        let lookup = state.glob_query(|state| self.lookup_in_module(input, segments, depth, state));
        self.target_of(scope.file, lookup)
    }
}
