use super::super::names::Modules;
use super::LangFactMap;
use std::collections::BTreeSet;

/// Python runs each regular package on the way to the imported module.
/// Follow the chosen file, since another import root may share its prefixes.
pub(super) fn link(facts: &mut LangFactMap, resolved: &Modules) {
    for (path, modules) in resolved {
        let file = &facts.files[path];
        let mut imports = BTreeSet::new();
        for name in &file.imports {
            // Relative imports in nested configured packages use the exact
            // module index, just as they do during graph construction.
            let target = modules.get(name).or_else(|| {
                let mut paths = facts
                    .files_by_module
                    .get(name)?
                    .iter()
                    .filter(|p| facts.files[*p].package == file.package);
                let target = paths.next()?;
                paths.next().is_none().then_some(target)
            });
            let Some(target) = target else { continue };
            imports.insert(target.clone());
            let skip = 1 + usize::from(target.ends_with("__init__.py"));
            for dir in target
                .ancestors()
                .skip(skip)
                .take(name.matches('.').count())
            {
                let init = dir.join("__init__.py");
                if facts.files.contains_key(&init) {
                    imports.insert(init);
                }
            }
        }
        imports.remove(path);
        facts
            .files
            .get_mut(path)
            .expect("indexed importer")
            .resolved_imports = imports.into_iter().collect();
    }
}
