//! The imports that a module takes in with `include!`. They stand in the module,
//! so their paths start there and not in the included file.
use super::super::syntax::ScopedPath;
use super::{Module, Modules};
use crate::fx::{fx_map, FxHashMap};
use std::path::Path;

/// An import, and the file it is written in.
type Import<'a> = (&'a Path, &'a ScopedPath);
pub(super) type IncludedImports<'a> = FxHashMap<Module<'a>, FxHashMap<&'a str, Vec<Import<'a>>>>;
pub(super) type IncludedGlobs<'a> = FxHashMap<Module<'a>, Vec<Import<'a>>>;
/// A module, and a glob import that stands in it.
pub(in super::super) type PlacedGlob<'a> = (Module<'a>, Import<'a>);

impl<'a> Modules<'a> {
    pub(super) fn list_included_imports(&self) -> IncludedImports<'a> {
        let mut found: IncludedImports<'a> = fx_map();
        for module in self.includes_by_module.keys() {
            for part in self.parts(module).skip(1) {
                let Some((_, parsed)) = self.inventory.get(part.file).copied() else {
                    continue;
                };
                let bindings = parsed.bindings.iter();
                for binding in bindings.filter(|b| b.path.scope.is_empty()) {
                    let names = found.entry(module.clone()).or_default();
                    let imports = names.entry(&binding.name).or_default();
                    imports.push((part.file, &binding.path));
                }
            }
        }
        found
    }

    pub(super) fn list_globs(&self) -> Vec<PlacedGlob<'a>> {
        let mut found = Vec::new();
        for (&file, (_, parsed)) in &self.inventory {
            for glob in &parsed.globs {
                let inline = glob.path.scope.clone();
                found.push((Module { file, inline }, (file, &glob.path)));
            }
        }
        for (module, globs) in &self.included_globs {
            found.extend(globs.iter().map(|glob| (module.clone(), *glob)));
        }
        found
    }

    pub(super) fn list_included_globs(&self) -> IncludedGlobs<'a> {
        let mut found: IncludedGlobs<'a> = fx_map();
        for module in self.includes_by_module.keys() {
            for part in self.parts(module).skip(1) {
                let Some((_, parsed)) = self.inventory.get(part.file).copied() else {
                    continue;
                };
                let globs = parsed.globs.iter().map(|glob| &glob.path);
                for path in globs.filter(|path| path.scope.is_empty()) {
                    let globs = found.entry(module.clone()).or_default();
                    globs.push((part.file, path));
                }
            }
        }
        found
    }

    /// The glob imports that stand in `module`, with the file of each.
    pub(in super::super) fn globs_of<'s>(
        &'s self,
        module: &'s Module<'a>,
    ) -> impl Iterator<Item = Import<'a>> + 's {
        let own = self.inventory.get(module.file).into_iter();
        let own = own.flat_map(|(_, parsed)| &parsed.globs);
        let own = own.filter(|glob| glob.path.scope == module.inline);
        let included = self.included_globs.get(module).into_iter().flatten();
        own.map(|glob| (module.file, &glob.path))
            .chain(included.copied())
    }

    /// The imports of `name` in the files that `module` includes.
    pub(in super::super) fn included_imports(
        &self,
        module: &Module<'a>,
        name: &str,
    ) -> &[Import<'a>] {
        let names = self.included_imports.get(module);
        let imports = names.and_then(|names| names.get(name));
        imports.map(Vec::as_slice).unwrap_or_default()
    }
}
