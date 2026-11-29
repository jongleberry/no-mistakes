use super::modules::{Module, Modules};
use super::syntax::ScopedPath;
use crate::fx::FxHashMap;
use std::path::Path;

pub(super) fn resolve_use<'a>(
    path: &ScopedPath,
    file: &'a Path,
    owner: &Path,
    modules: &Modules<'a>,
    crate_names: &FxHashMap<&str, Vec<&Path>>,
) -> Option<Module<'a>> {
    let (head, rest) = path.segments.split_first()?;
    let current = Module {
        file,
        inline: path.scope.clone(),
    };
    match head.as_str() {
        "super" => {
            let mut module = modules.parent(current)?;
            let mut suffix = rest;
            while let Some((qualifier, remaining)) = suffix.split_first() {
                if qualifier != "super" {
                    break;
                }
                module = modules.parent(module)?;
                suffix = remaining;
            }
            modules.resolve(module, suffix)
        }
        "self" => modules.resolve(current, rest),
        "crate" => modules.resolve(modules.crate_root(file, owner)?, rest),
        external => {
            let [target] = crate_names.get(external)?.as_slice() else {
                return None;
            };
            let entry = modules.files.get(&target.join("src/lib.rs"))?;
            modules.resolve(Module::root(entry), rest)
        }
    }
}
