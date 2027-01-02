use super::{imported_origin, FileFacts, HashMap, ImportResolverFacade, Path, PathBuf};
use no_mistakes_ts_analysis::ts_resolver::has_explicit_non_source_extension;

fn evidence(file: &FileFacts) -> bool {
    file.class_fields.members.runtime_queue_package
        || file.class_fields.members.queue_factory_or_require
        || !file.queue_bindings.is_empty()
        || !file.queue_exports.is_empty()
}

pub(super) fn local<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    id: u32,
) -> bool {
    let file = &facts[path];
    if evidence(file) {
        return true;
    }
    let Some(names) = file.class_fields.members.sources.get(&id) else {
        return false;
    };
    // Only receiver sources seed the walk. Once a factory hides the value,
    // any of its imports can supply the queue, including another wrapper.
    let mut pending = names.iter().map(|name| (path, name)).collect::<Vec<_>>();
    let mut visited = std::collections::HashSet::new();
    while let Some((from, name)) = pending.pop() {
        let file = &facts[from];
        if file.class_fields.members.type_only_imports.contains(name) {
            continue;
        }
        let (source, target) = if let Some(source) = file.namespace_imports.get(name) {
            let target = resolver
                .resolve(source, from)
                .and_then(|p| remapper.remap(&p));
            (source.as_str(), target)
        } else if let Some((source, _)) = crate::export_origin::imported_binding(file, name) {
            let target =
                imported_origin(facts, resolver, remapper, from, name).map(|origin| origin.file);
            (source, target)
        } else {
            // Mutable destructuring can also record a local identifier.
            continue;
        };
        let Some((path, wrapper)) = target.as_ref().and_then(|p| facts.get_key_value(p)) else {
            if !has_explicit_non_source_extension(Path::new(source))
                && (source.starts_with('.') || resolver.matches_paths_alias(source, from))
            {
                return true;
            }
            continue;
        };
        if evidence(wrapper) {
            return true;
        }
        if visited.insert(path) {
            let imports = wrapper.imports.iter().map(|binding| &binding.local);
            pending.extend(
                imports
                    .chain(wrapper.namespace_imports.keys())
                    .map(|local| (path.as_path(), local)),
            );
        }
    }
    false
}
