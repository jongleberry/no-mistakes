use super::{imported_origin, FileFacts, HashMap, ImportResolverFacade, Path, PathBuf};

fn evidence(file: &FileFacts) -> bool {
    file.has_queue_package_import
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
    names.iter().any(|name| {
        let source = if let Some(source) = file.namespace_imports.get(name) {
            resolver
                .resolve(source, path)
                .and_then(|p| remapper.remap(&p))
        } else if file.imports.iter().any(|binding| binding.local == *name) {
            imported_origin(facts, resolver, remapper, path, name).map(|origin| origin.file)
        } else {
            // Mutable destructuring can also record a local identifier.
            return false;
        };
        let Some((path, wrapper)) = source.as_ref().and_then(|p| facts.get_key_value(p)) else {
            return true;
        };
        // A factory can return an imported queue without constructing one.
        // Check one hop for evidence without inferring a receiver identity.
        evidence(wrapper)
            || wrapper.imports.iter().any(|binding| {
                imported_origin(facts, resolver, remapper, path, &binding.local)
                    .and_then(|origin| facts.get(&origin.file))
                    .is_some_and(evidence)
            })
    })
}
