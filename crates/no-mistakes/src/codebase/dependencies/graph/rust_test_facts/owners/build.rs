//! Build scripts are entry points only in their own compilation. A library
//! can mount the same file as a module and resolve its children differently.
use super::{declared_files, syntax, Path, PathSet};
use syntax::unexpanded::Target;

#[derive(Default)]
pub(in super::super) struct BuildFiles {
    pub(in super::super) files: PathSet,
    pub(in super::super) incomplete: bool,
}

impl BuildFiles {
    pub(super) fn modules<'a>(
        &mut self,
        file: &Path,
        source: &syntax::Parsed,
        inventory: &'a PathSet,
        directory_owned: bool,
        pending: &mut Vec<(&'a Path, bool)>,
    ) {
        // Block-local and relocated modules have no ordinary name-resolution link.
        let extra = source
            .unexpanded
            .written
            .iter()
            .filter_map(|item| match &item.target {
                Target::Module(module) if item.within.is_none() && !item.quoted => Some(module),
                _ => None,
            });
        for declaration in source.modules.iter().chain(extra).filter(|m| !m.test_only) {
            let children = declared_files(file, declaration, inventory, directory_owned, true);
            let expected = 1 + declaration
                .conditional_paths
                .iter()
                .filter(|(_, test)| !test)
                .count();
            let mut resolved = 0;
            for child in children.into_iter().filter(|child| !child.test_only) {
                resolved += 1;
                pending.push((child.file, child.by_path));
            }
            self.incomplete |= resolved < expected;
        }
    }
}
