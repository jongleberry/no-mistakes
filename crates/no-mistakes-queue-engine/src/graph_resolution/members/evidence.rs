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
        if let Some(source) = file.namespace_imports.get(name) {
            return resolver
                .resolve(source, path)
                .and_then(|p| remapper.remap(&p))
                .is_some_and(|p| evidence(&facts[&p]));
        }
        imported_origin(facts, resolver, remapper, path, name)
            .is_some_and(|origin| evidence(&facts[&origin.file]))
    })
}
