use super::resolve_index::{Module, RustCallIndex};
use super::resolve_state::ResolveState;
use super::resolve_type_paths::{TypeLookup, TypeTarget};
use super::resolve_visibility::{ModuleLookupInput, ModuleRef};
use std::path::Path;

impl RustCallIndex<'_> {
    /// The modules that the path of `pub(in path)` names.
    pub(super) fn visibility_scopes(&self, owner: ModuleRef<'_>, path: &[String]) -> Vec<Module> {
        let Some((head, rest)) = path.split_first() else {
            return Vec::new();
        };
        let (anchors, suffix) = self.resolve_anchors(owner.0, owner.1, head, rest);
        if anchors.is_empty() && head == "crate" {
            return self
                .module_ancestors(owner)
                .into_iter()
                .filter(|module| self.can_be_named(module, rest))
                .collect();
        }
        anchors
            .iter()
            .filter_map(|(file, mod_path)| {
                let input = ModuleLookupInput {
                    viewer: owner,
                    file,
                    mod_path,
                    gated: false,
                };
                match self.type_in_module(input, suffix, 16, &mut ResolveState::default()) {
                    TypeLookup::Found(TypeTarget::Module(module)) => Some(module),
                    _ => None,
                }
            })
            .collect()
    }

    /// Whether a module of a crate without a known root fits the end of a
    /// path. The path has to name a module above the item, so its last names
    /// identify that module when an `include!` hides the first ones.
    fn can_be_named(&self, (file, mod_path): &Module, names: &[String]) -> bool {
        let Some((name, above)) = names.split_last() else {
            return false;
        };
        self.parent_modules(file, mod_path).iter().any(|parent| {
            let declared = self.child_module(&parent.0, &parent.1, name);
            let top = self.parent_modules(&parent.0, &parent.1).is_empty();
            declared.is_some_and(|child| child == (file.clone(), mod_path.clone()))
                && (top || self.can_be_named(parent, above))
        }) || self.is_unrooted_file(file, mod_path, name)
    }

    /// A file that nothing declares has the module name that its path gives.
    fn is_unrooted_file(&self, file: &Path, mod_path: &[String], name: &str) -> bool {
        let stem = match file.file_stem() {
            Some(stem) if stem == "mod" => file.parent().and_then(Path::file_name),
            stem => stem,
        };
        mod_path.is_empty()
            && self.parent_modules(file, mod_path).is_empty()
            && stem.is_some_and(|stem| stem == name)
    }
}
