//! The module names that a build can take from a glob import instead.
use super::{Module, Modules};
use crate::fx::{fx_map, FxHashMap, FxHashSet};
use std::path::Path;

impl<'a> Modules<'a> {
    /// The modules with a glob import and a child module that a build can lack,
    /// and the names of those children. A child that every build has hides what
    /// the globs bring in under its name. A name that no other module holds is
    /// left out, so that most names never search the globs.
    pub(super) fn conditional_beside_globs(&self) -> FxHashMap<Module<'a>, FxHashSet<&'a str>> {
        let mut found: FxHashMap<Module<'a>, FxHashSet<&'a str>> = fx_map();
        for (&file, (_, parsed)) in &self.inventory {
            for glob in &parsed.globs {
                let module = Module {
                    file,
                    inline: glob.path.scope.clone(),
                };
                if !found.contains_key(&module) {
                    let names = self.conditional_children(&module);
                    found.insert(module, names);
                }
            }
        }
        let shared = self.names_of_several_modules();
        found.retain(|_, names| {
            names.retain(|name| shared.contains(name));
            !names.is_empty()
        });
        found
    }

    fn names_of_several_modules(&self) -> FxHashSet<&'a str> {
        let mut first: FxHashMap<&'a str, (&'a Path, &'a [String])> = fx_map();
        let mut shared = FxHashSet::default();
        for (&file, (_, parsed)) in &self.inventory {
            let declared = parsed.decls.iter().map(|decl| (&decl.name, &decl.scope));
            let imported = parsed.bindings.iter().map(|b| (&b.name, &b.path.scope));
            for (name, scope) in declared.chain(imported) {
                let place = (file, scope.as_slice());
                if *first.entry(name).or_insert(place) != place {
                    shared.insert(name.as_str());
                }
            }
        }
        shared
    }

    fn conditional_children(&self, module: &Module<'a>) -> FxHashSet<&'a str> {
        let mut names = FxHashSet::default();
        for part in self.parts(module) {
            // What decides whether a build has the `include!` is not recorded.
            let included = part != *module;
            for (name, files) in self.children.get(&part).into_iter().flatten() {
                let lacked = |file| {
                    let source = self.inventory.get(file);
                    source.is_some_and(|(_, parsed)| parsed.conditional)
                };
                if included || files.all().any(lacked) {
                    names.insert(*name);
                }
            }
            let Some((_, parsed)) = self.inventory.get(part.file).copied() else {
                continue;
            };
            let inline = parsed.inline_modules.iter().filter(|_| included);
            for (scope, name) in parsed.conditional_modules.iter().chain(inline) {
                if *scope == part.inline {
                    names.insert(name);
                }
            }
        }
        names
    }
}
