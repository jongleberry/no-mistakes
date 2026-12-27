use super::super::names::Modules;
use super::{LangFactMap, Package};
use std::collections::BTreeSet;
use std::path::PathBuf;

/// Python runs each regular package on the way to the imported module.
/// Follow the chosen file, since another import root may share its prefixes.
pub(super) fn link(
    facts: &mut LangFactMap,
    resolved: &Modules,
    calls: &Modules,
    packages: &[Package],
    inventory: &[PathBuf],
) {
    for (path, modules) in resolved {
        let file = &facts.files[path];
        let mut imports = BTreeSet::new();
        let mut direct = BTreeSet::new();
        // Literal calls run the same package initializers as imports, but do
        // not introduce bindings into the importing module.
        let targets = calls.get(path);
        for name in file
            .imports
            .iter()
            .chain(targets.into_iter().flat_map(|m| m.keys()))
        {
            // Relative imports in nested configured packages use the exact
            // module index, just as they do during graph construction.
            let target = modules
                .get(name)
                .or_else(|| targets?.get(name))
                .or_else(|| {
                    let mut paths = facts
                        .files_by_module
                        .get(name)?
                        .iter()
                        .filter(|p| facts.files[*p].package == file.package);
                    let target = paths.next()?;
                    paths.next().is_none().then_some(target)
                });
            let Some(target) = target else {
                if let Some(own) = packages
                    .iter()
                    .find(|p| Some(&p.name) == file.package.as_ref())
                {
                    namespace_parents(facts, packages, own, name, &mut imports, inventory);
                }
                continue;
            };
            direct.insert(target.clone());
            let skip = 1 + usize::from(target.ends_with("__init__.py"));
            for dir in target
                .ancestors()
                .skip(skip)
                .take(name.matches(['.', '/', '\\']).count())
            {
                let init = dir.join("__init__.py");
                if facts.files.contains_key(&init) {
                    imports.insert(init);
                }
            }
        }
        imports.remove(path);
        let implicit: BTreeSet<_> = imports.difference(&direct).cloned().collect();
        if !implicit.is_empty() {
            facts.implicit_initializers.insert(path.clone(), implicit);
        }
        imports.extend(direct);
        imports.remove(path);
        facts
            .files
            .get_mut(path)
            .expect("indexed importer")
            .resolved_imports = imports.into_iter().collect();
    }
}

/// A namespace directory has no file of its own. Link its regular parents
/// only when a visible descendant establishes that the directory exists.
fn namespace_parents(
    facts: &LangFactMap,
    packages: &[Package],
    own: &Package,
    name: &str,
    imports: &mut BTreeSet<PathBuf>,
    inventory: &[PathBuf],
) {
    let mut local = false;
    for (end, _) in name.match_indices('.') {
        let prefix = &name[..end];
        let mut found = own.find(facts, prefix, true);
        local |= !found.is_empty();
        if !local {
            found.extend(packages.iter().flat_map(|p| p.find(facts, prefix, false)));
        }
        if found.len() > 1 {
            break;
        }
        let Some(init) = found.first() else { continue };
        if !init.ends_with("__init__.py") {
            break;
        }
        let Some(parent) = init.parent() else {
            continue;
        };
        let mut dir = parent.to_path_buf();
        dir.extend(name[end + 1..].split('.'));
        // FileInventory is sorted by OS strings. Include a separator in the
        // search key so a sibling like data.json cannot hide data/schema.json.
        dir.push("");
        let index = inventory.partition_point(|path| path.as_os_str() < dir.as_os_str());
        if inventory
            .get(index)
            .is_some_and(|path| path.starts_with(&dir))
        {
            imports.insert((*init).clone());
        }
    }
}
