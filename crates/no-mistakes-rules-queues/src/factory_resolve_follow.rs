use super::{FileFacts, ImportResolverFacade};
use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
pub(crate) enum Want<'a> {
    Property(&'a str),
    StableString,
    StableName,
    Queue,
    Either,
    Definition,
}

pub(crate) fn lookup<R: ImportResolverFacade>(
    facts: &std::collections::HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    local: &str,
    want: Want<'_>,
) -> Option<String> {
    Follow::new(facts, resolver, remapper).resolve(path, local, want)
}

pub(super) fn reexport_queue<R: ImportResolverFacade>(
    facts: &std::collections::HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    file: &FileFacts,
    exported: &str,
    local: &str,
) -> Option<String> {
    if let Some((specifier, imported)) = file.export_from.get(exported).cloned() {
        return lookup_export(
            facts,
            resolver,
            remapper,
            path,
            &specifier,
            &imported,
            Want::Queue,
        );
    }
    file.queue_bindings
        .get(local)
        .cloned()
        .or_else(|| lookup(facts, resolver, remapper, path, local, Want::Queue))
}

pub(crate) fn lookup_export<R: ImportResolverFacade>(
    facts: &std::collections::HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    specifier: &str,
    imported: &str,
    want: Want<'_>,
) -> Option<String> {
    Follow::new(facts, resolver, remapper).follow_source(path, specifier, imported, want)
}

pub(crate) struct QueueOrigin {
    pub path: PathBuf,
    pub binding: String,
    pub queue_name: String,
}

pub(crate) fn lookup_queue_origin<R: ImportResolverFacade>(
    facts: &std::collections::HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    local: &str,
) -> Option<QueueOrigin> {
    let mut follow = Follow::new(facts, resolver, remapper);
    let queue_name = follow.resolve(path, local, Want::Definition)?;
    Some(QueueOrigin {
        path: follow.origin?,
        binding: follow.origin_binding?,
        queue_name,
    })
}

/// Whether an import holds a queue, with or without a file that declares it.
pub(crate) fn names_a_queue<R: ImportResolverFacade>(
    facts: &std::collections::HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    binding: &str,
) -> bool {
    lookup(facts, resolver, remapper, path, binding, Want::Queue).is_some()
}

#[path = "factory_resolve_follower.rs"]
mod follower;
use follower::Follow;
