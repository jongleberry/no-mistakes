use super::resolve::RustCallIndex;
use super::types::RustVisibility;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RustVisibilityCheck {
    Visible,
    Hidden,
    Undecided,
}

/// Use-site for a glob import visibility check: the module that owns the
/// glob `use` binding. `Ungated` opts out of visibility filtering, which is
/// the behavior ordinary (non-glob) path resolution keeps.
#[derive(Clone, Copy)]
pub(super) enum GlobGate<'a> {
    Ungated,
    UseSite {
        file: &'a Path,
        mod_path: &'a [String],
    },
}

/// Inputs walking into one module: the resolution `origin`, the module
/// (`file`, `mod_path`) the walk starts from, and the visibility `gate`.
#[derive(Clone, Copy)]
pub(super) struct ModuleLookupInput<'a> {
    pub origin: &'a Path,
    pub file: &'a Path,
    pub mod_path: &'a [String],
    pub gate: GlobGate<'a>,
}

/// Outcome of looking a candidate name up in one module. `Empty` means the
/// module is proven not to provide the name to this use site; `Undecided`
/// means the lookup cannot be settled either way.
pub(super) enum ModuleLookup {
    Found(super::resolve::TargetPair),
    Empty,
    Undecided,
}

impl RustCallIndex<'_> {
    /// True when (`file`, `mod_path`) is the ancestor module or one of its
    /// descendants, walking the same module-parent chain `super` resolution
    /// uses. `None` when a module link is ambiguous.
    pub(super) fn module_within(
        &self,
        file: &Path,
        mod_path: &[String],
        ancestor_file: &Path,
        ancestor_mod: &[String],
    ) -> Option<bool> {
        let mut cur_file = file.to_path_buf();
        let mut cur_mod = mod_path.to_vec();
        let mut hops = 0usize;
        loop {
            if cur_file == ancestor_file && cur_mod == ancestor_mod {
                return Some(true);
            }
            if cur_mod.pop().is_none() {
                match self.parent_mod_files.get(&cur_file) {
                    Some(Some((pf, pm))) => {
                        cur_file = pf.clone();
                        cur_mod = pm.clone();
                    }
                    Some(None) => return None,
                    None => return Some(false),
                }
            }
            hops += 1;
            if hops > 64 {
                return None;
            }
        }
    }

    /// Whether an item with `visibility` declared in (`def_file`, `def_mod`)
    /// is visible from (`use_file`, `use_mod`).
    pub(super) fn visible_from(
        &self,
        use_file: &Path,
        use_mod: &[String],
        def_file: &Path,
        def_mod: &[String],
        visibility: RustVisibility,
    ) -> RustVisibilityCheck {
        match visibility {
            RustVisibility::Public => RustVisibilityCheck::Visible,
            RustVisibility::Crate => {
                let use_crate = self.file_crate.get(use_file).map(|(name, _)| name);
                let def_crate = self.file_crate.get(def_file).map(|(name, _)| name);
                match (use_crate, def_crate) {
                    (Some(left), Some(right)) if left == right => RustVisibilityCheck::Visible,
                    (Some(_), Some(_)) => RustVisibilityCheck::Hidden,
                    _ => RustVisibilityCheck::Undecided,
                }
            }
            RustVisibility::Private => {
                match self.module_within(use_file, use_mod, def_file, def_mod) {
                    Some(true) => RustVisibilityCheck::Visible,
                    Some(false) => RustVisibilityCheck::Hidden,
                    None => RustVisibilityCheck::Undecided,
                }
            }
            RustVisibility::Super => {
                let mut parent_file = def_file.to_path_buf();
                let mut parent_mod = def_mod.to_vec();
                if parent_mod.pop().is_none() {
                    match self.parent_mod_files.get(&parent_file) {
                        Some(Some((pf, pm))) => {
                            parent_file = pf.clone();
                            parent_mod = pm.clone();
                        }
                        _ => return RustVisibilityCheck::Undecided,
                    }
                }
                match self.module_within(use_file, use_mod, &parent_file, &parent_mod) {
                    Some(true) => RustVisibilityCheck::Visible,
                    Some(false) => RustVisibilityCheck::Hidden,
                    None => RustVisibilityCheck::Undecided,
                }
            }
            RustVisibility::Restricted => RustVisibilityCheck::Undecided,
        }
    }

    /// Visibility gate for one declaration candidate. Without a gate every
    /// item counts as visible, which keeps ordinary path resolution unchanged.
    pub(super) fn decl_gate_check(
        &self,
        gate: GlobGate<'_>,
        parsed: &super::types::RustFileInvocations,
        cur_file: &Path,
        cur_mod: &[String],
        decl: &super::types::RustCallableDecl,
    ) -> RustVisibilityCheck {
        let GlobGate::UseSite {
            file: use_file,
            mod_path: use_mod,
        } = gate
        else {
            return RustVisibilityCheck::Visible;
        };
        // A function in a trait impl or trait body carries no visibility of
        // its own (`pub` is not allowed there); the visibility of the type or
        // trait decides instead.
        let item = if decl.trait_member {
            RustVisibilityCheck::Visible
        } else {
            self.visible_from(use_file, use_mod, cur_file, cur_mod, decl.visibility)
        };
        if item != RustVisibilityCheck::Visible {
            return item;
        }
        let Some(owner) = decl.owner_type.as_deref() else {
            return item;
        };
        let type_visibility = parsed
            .types
            .iter()
            .find(|(m, n, _)| m == cur_mod && n == owner)
            .map(|(_, _, vis)| *vis);
        let Some(type_visibility) = type_visibility else {
            // The owner type or trait is declared outside this file, so its
            // visibility cannot be read here: undecided for a trait member,
            // whose own visibility is never a signal.
            return if decl.trait_member {
                RustVisibilityCheck::Undecided
            } else {
                item
            };
        };
        match self.visible_from(use_file, use_mod, cur_file, cur_mod, type_visibility) {
            RustVisibilityCheck::Visible => item,
            other => other,
        }
    }

    pub(super) fn use_gate_check(
        &self,
        gate: GlobGate<'_>,
        cur_file: &Path,
        binding_mod: &[String],
        binding: &super::types::RustUseBinding,
    ) -> RustVisibilityCheck {
        let GlobGate::UseSite {
            file: use_file,
            mod_path: use_mod,
        } = gate
        else {
            return RustVisibilityCheck::Visible;
        };
        self.visible_from(use_file, use_mod, cur_file, binding_mod, binding.visibility)
    }
}
