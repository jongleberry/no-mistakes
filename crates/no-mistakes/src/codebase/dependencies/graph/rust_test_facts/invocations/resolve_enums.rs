use super::resolve::RustCallIndex;
use super::resolve_helpers::lookup_use;
use super::resolve_state::ResolveState;
use super::types::ResolveScope;
use std::path::Path;

impl RustCallIndex<'_> {
    /// Prove that a glob target path ends at a known enum and return its
    /// variant names. `use Enum::*` brings only the variants into scope, so
    /// such a glob is decidable even though an enum is not a module. `None`
    /// when the target cannot be proven to be an enum.
    pub(super) fn resolve_enum_variants(
        &self,
        scope: ResolveScope<'_>,
        segments: &[String],
        absolute: bool,
        depth: usize,
        state: &mut ResolveState,
    ) -> Option<Vec<String>> {
        if depth == 0 {
            return None;
        }
        let (name, prefix) = segments.split_last()?;
        if !prefix.is_empty() {
            let (file, mod_path) =
                self.resolve_module_path(scope, prefix, absolute, depth - 1, state)?;
            return self.enum_variants_in(&file, &mod_path, name);
        }
        if absolute {
            return self.enum_variants_in_crate_root(scope.file, name);
        }
        self.enum_in_scope_chain(scope, name, depth, state)
    }

    fn enum_variants_in(
        &self,
        file: &Path,
        mod_path: &[String],
        name: &str,
    ) -> Option<Vec<String>> {
        self.files
            .get(file)?
            .enums
            .iter()
            .find_map(|(m, n, variants)| (m == mod_path && n == name).then(|| variants.clone()))
    }

    fn enum_variants_in_crate_root(&self, file: &Path, name: &str) -> Option<Vec<String>> {
        let (_, crate_root) = self.file_crate.get(file)?;
        self.enum_variants_in(crate_root, &[], name)
    }

    /// Unqualified single-segment enum lookup: a non-glob `use` in scope can
    /// import the enum, and items of ancestor modules are visible unqualified
    /// in Rust, walking the same module-parent chain `super` resolution uses.
    /// Anything else (a glob-imported enum, an external one) stays unproven.
    fn enum_in_scope_chain(
        &self,
        scope: ResolveScope<'_>,
        name: &str,
        depth: usize,
        state: &mut ResolveState,
    ) -> Option<Vec<String>> {
        let Some(parsed) = self.files.get(scope.file) else {
            return None;
        };
        if let Some(idx) = self.uses_by_file.get(scope.file) {
            if let Some(binding) = lookup_use(parsed, idx, scope.mod_path, scope.block_id, name) {
                if !state.enter_use(binding) {
                    return None;
                }
                let binding_scope = ResolveScope {
                    file: scope.file,
                    mod_path: &binding.mod_path,
                    block_id: binding.block_id,
                };
                let result = self.resolve_enum_variants(
                    binding_scope,
                    &binding.segments,
                    binding.absolute,
                    depth - 1,
                    state,
                );
                state.exit_use(binding);
                return result;
            }
        }
        let mut cur_file = scope.file.to_path_buf();
        let mut cur_mod = scope.mod_path.to_vec();
        let mut hops = 0usize;
        loop {
            // A nearer non-enum type shadows an outer enum, so the target is
            // only proven when the first type of this name is the enum.
            let type_present = self.files.get(&cur_file).is_some_and(|parsed| {
                parsed
                    .types
                    .iter()
                    .any(|(m, n, _)| *m == cur_mod && n == name)
            });
            if type_present {
                return self.enum_variants_in(&cur_file, &cur_mod, name);
            }
            if cur_mod.pop().is_none() {
                match self.parent_mod_files.get(&cur_file) {
                    Some(Some((pf, pm))) => {
                        cur_file = pf.clone();
                        cur_mod = pm.clone();
                    }
                    _ => return None,
                }
            }
            hops += 1;
            if hops > 64 {
                return None;
            }
        }
    }
}
