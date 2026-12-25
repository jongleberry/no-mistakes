use super::{Module, Resolver, ScopedPath};
use std::ops::ControlFlow;
use std::path::Path;

pub(super) struct LexicalPath<'s> {
    pub(super) head: &'s str,
    pub(super) rest: &'s [String],
    pub(super) segments: &'s [String],
    pub(super) path: &'s ScopedPath,
    pub(super) aliases_left: usize,
}

/// Whether `path` is the import `binding` itself, as written. A file lists
/// each import twice, so `use name::name;` is not told apart by address.
fn same_import(path: &ScopedPath, binding: &ScopedPath) -> bool {
    path.import == binding.import
        && path.block == binding.block
        && path.scope == binding.scope
        && path.segments == binding.segments
}

impl<'a> Resolver<'a, '_> {
    pub(super) fn is_legacy_import(&self, file: &'a Path, head: &str, path: &ScopedPath) -> bool {
        let package = self
            .modules
            .owner(file)
            .and_then(|owner| self.packages.get(owner));
        path.import.is_some_and(|import| import || path.absolute)
            && package.is_some_and(|package| {
                package.legacy(|| self.modules.crate_root(file).map(|root| root.file))
            })
            && !matches!(head, "self" | "super" | "crate")
    }

    pub(super) fn has_local_name(&self, module: &Module<'a>, name: &str) -> bool {
        self.modules.child(module, name).is_some()
            || self.modules.binding(module, name).is_some()
            || self.modules.declares_type(module, name)
    }

    /// Whether `path` is an import of `head` itself. It cannot name itself, or a
    /// conditional rival that a build has instead of it, so `head` is outside.
    fn binds_itself(&self, module: &Module<'a>, head: &str, path: &ScopedPath) -> bool {
        path.import.is_some()
            && self.modules.child(module, head).is_none()
            && !self.modules.declares_type(module, head)
            && self
                .modules
                .bindings_named(module, head)
                .any(|binding| same_import(path, binding))
    }

    pub(super) fn resolve_lexical(
        &self,
        current: Module<'a>,
        lexical: LexicalPath<'_>,
    ) -> ControlFlow<Option<Module<'a>>> {
        let LexicalPath {
            head,
            rest,
            segments,
            path,
            aliases_left,
        } = lexical;
        if let Some(binding) = self.modules.block_binding(&current, path.block, head) {
            let Some(binding) = binding else {
                return ControlFlow::Break(None);
            };
            if !same_import(path, binding) {
                return ControlFlow::Break(self.resolve_binding(
                    current,
                    binding,
                    rest,
                    aliases_left,
                ));
            }
        }
        if self.binds_itself(&current, head, path) {
            return ControlFlow::Continue(());
        }
        if matches!(head, "self" | "super" | "crate") || self.has_local_name(&current, head) {
            let local = self.local_path(current, head, rest, segments);
            return ControlFlow::Break(
                local.and_then(|(module, suffix)| self.resolve_in(module, suffix, aliases_left)),
            );
        }
        // The name can also be a crate, so the path still looks there.
        if self.includes(&current, head) {
            self.pass_beside(&current, segments, aliases_left, false);
        }
        ControlFlow::Continue(())
    }
}
