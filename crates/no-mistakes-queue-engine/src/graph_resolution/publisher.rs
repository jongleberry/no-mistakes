use super::{FileFacts, HashMap, ImportResolverFacade, LocalQueue, Path, PathBuf, ProducerBinding};
use crate::publishers::{possible, Source};
// An unreadable relative import or configured factory can still hide a Broadcast.
pub(super) fn plausible<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    binding: &ProducerBinding,
) -> bool {
    use crate::export_origin::{follow_export_candidates, ExportEnd, FollowKind};
    let file = &facts[path];
    let name = match binding {
        ProducerBinding::Named(name) => name,
        ProducerBinding::Local(at)
            if possible(facts, resolver, remapper, path, Source::Binding(*at)) =>
        {
            return true
        }
        ProducerBinding::Local(at) if file.publish_results.contains_key(at) => {
            return possible_result(facts, resolver, remapper, path, *at, false);
        }
        ProducerBinding::Local(at) => match file.queue_declarations.get(at) {
            Some(LocalQueue::ImportedQueue(name)) => name,
            Some(_) => return true,
            None => return file.unnamed_factory_queues.contains_key(at),
        },
        _ => return false,
    };
    let Some((source, imported)) = crate::export_origin::imported_binding(file, name) else {
        return false;
    };
    let Some(target) = resolver
        .resolve(source, path)
        .and_then(|file| remapper.remap(&file))
    else {
        return source.starts_with("./") || source.starts_with("../");
    };
    let followed = follow_export_candidates(
        facts,
        resolver,
        remapper,
        &target,
        imported,
        FollowKind::Value,
    );
    match followed.followed.end {
        Some(ExportEnd::Origin(origin)) => {
            let file = &facts[&origin.file];
            file.publishers
                .exports
                .get(&origin.binding)
                .is_some_and(|id| {
                    possible(
                        facts,
                        resolver,
                        remapper,
                        &origin.file,
                        Source::Binding(*id),
                    )
                })
                || file
                    .queue_binding_declarations
                    .contains_key(&origin.binding)
                || file
                    .exported_publish_results
                    .get(&origin.binding)
                    .is_some_and(|&(at, part)| {
                        possible_result(facts, resolver, remapper, &origin.file, at, part)
                    })
        }
        Some(ExportEnd::NoFacts { .. }) => true,
        None => followed.unresolved,
    }
}

fn possible_result<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    at: u32,
    destructured: bool,
) -> bool {
    let file = &facts[path];
    let (source, export) = &file.publish_results[&at];
    let Some(source) = source else {
        // A factory returning a container need not return a Broadcast itself.
        return destructured
            || possible(
                facts,
                resolver,
                remapper,
                path,
                Source::Factory(export.clone()),
            );
    };
    if destructured {
        return source.starts_with('.')
            || resolver.matches_paths_alias(source, path)
            || resolver
                .resolve(source, path)
                .and_then(|p| remapper.remap(&p))
                .is_some();
    }
    possible(
        facts,
        resolver,
        remapper,
        path,
        Source::Imported((source.clone(), export.clone()), true),
    )
}
