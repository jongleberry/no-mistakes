use super::resolve::TargetPair;
use super::resolve_index::{Module, RustCallIndex};
use super::resolve_target::{named_functions, RepoTarget};
use super::types::{RustCallableDecl, RustFileInvocations, RustVisibility};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RustVisibilityCheck {
    Visible,
    Hidden,
    Undecided,
}

pub(super) type ModuleRef<'a> = (&'a Path, &'a [String]);

/// One lookup in the module (`file`, `mod_path`) for the module `viewer`.
#[derive(Clone, Copy)]
pub(super) struct ModuleLookupInput<'a> {
    pub viewer: ModuleRef<'a>,
    pub file: &'a Path,
    pub mod_path: &'a [String],
    /// True when a glob import reads the module: it brings in only what the
    /// viewer can see. A written path names its item, so it is not filtered.
    pub gated: bool,
}

/// Outcome of looking a name up in one module.
pub(super) enum ModuleLookup {
    Found(TargetPair),
    /// The module does not provide the name to the viewer.
    Empty,
    /// The lookup cannot be settled. Holds the functions that can answer it.
    Undecided(Vec<RepoTarget>),
}

impl ModuleLookup {
    /// The same answer when it is not certain that the viewer can see it.
    pub(super) fn doubted(self) -> Self {
        match self {
            Self::Found(pair) => Self::Undecided(named_functions(&pair)),
            other => other,
        }
    }
}

impl RustCallIndex<'_> {
    /// The module and every module above it, through every file that declares
    /// it.
    pub(super) fn module_ancestors(&self, (file, mod_path): ModuleRef<'_>) -> Vec<Module> {
        let mut found: Vec<Module> = vec![(file.to_path_buf(), mod_path.to_vec())];
        let mut next = 0;
        while let Some((file, mod_path)) = found.get(next).cloned() {
            for parent in self.parent_modules(&file, &mod_path) {
                if !found.contains(&parent) {
                    found.push(parent);
                }
            }
            next += 1;
        }
        found
    }

    /// Whether `viewer` can see an item of the module `owner`.
    pub(super) fn visible_from(
        &self,
        viewer: ModuleRef<'_>,
        owner: ModuleRef<'_>,
        visibility: &RustVisibility,
    ) -> RustVisibilityCheck {
        if *visibility == RustVisibility::Public {
            return RustVisibilityCheck::Visible;
        }
        let above_viewer = self.module_ancestors(viewer);
        let contains_viewer = |(file, mod_path): &Module| {
            above_viewer.iter().any(|(f, m)| f == file && m == mod_path)
        };
        // Every restricted form includes the declaring module and what is
        // below it, also when the modules above it cannot be read.
        if contains_viewer(&(owner.0.to_path_buf(), owner.1.to_vec())) {
            return RustVisibilityCheck::Visible;
        }
        let visible = match visibility {
            RustVisibility::Public => true,
            RustVisibility::Private => false,
            RustVisibility::Crate => {
                // Two modules with a common file above them share a crate.
                let above_owner = self.module_ancestors(owner);
                above_owner
                    .iter()
                    .any(|(file, _)| above_viewer.iter().any(|(f, _)| f == file))
            }
            RustVisibility::Super => self
                .parent_modules(owner.0, owner.1)
                .iter()
                .any(contains_viewer),
            RustVisibility::In(path) => {
                let scopes = self.visibility_scopes(owner, path);
                if scopes.is_empty() {
                    return RustVisibilityCheck::Undecided;
                }
                scopes.iter().any(contains_viewer)
            }
            RustVisibility::Unreadable => return RustVisibilityCheck::Undecided,
        };
        if visible {
            RustVisibilityCheck::Visible
        } else if self.file_crates.contains_key(viewer.0) && self.file_crates.contains_key(owner.0)
        {
            RustVisibilityCheck::Hidden
        } else {
            // A file that no crate root reaches can have parents that the
            // repository does not show, such as a `mod` in a macro.
            RustVisibilityCheck::Undecided
        }
    }

    pub(super) fn decl_visibility(
        &self,
        input: ModuleLookupInput<'_>,
        parsed: &RustFileInvocations,
        decl: &RustCallableDecl,
    ) -> RustVisibilityCheck {
        if !input.gated {
            return RustVisibilityCheck::Visible;
        }
        let owner = (input.file, input.mod_path);
        // A trait does not allow `pub` on its functions: the visibility of the
        // type or the trait decides.
        if !decl.trait_member {
            let item = self.visible_from(input.viewer, owner, &decl.visibility);
            if item != RustVisibilityCheck::Visible {
                return item;
            }
        }
        let Some(owner_type) = decl.owner_type.as_deref() else {
            return RustVisibilityCheck::Visible;
        };
        let checks: Vec<RustVisibilityCheck> = parsed
            .types
            .iter()
            .filter(|(m, n, _)| m == input.mod_path && n == owner_type)
            .map(|(_, _, visibility)| self.visible_from(input.viewer, owner, visibility))
            .collect();
        // The type can be imported or come from a macro. The call names it, so
        // it is visible there, and the `impl` has no visibility of its own.
        if checks.is_empty() || checks.contains(&RustVisibilityCheck::Visible) {
            RustVisibilityCheck::Visible
        } else if checks.contains(&RustVisibilityCheck::Undecided) {
            RustVisibilityCheck::Undecided
        } else {
            RustVisibilityCheck::Hidden
        }
    }
}
