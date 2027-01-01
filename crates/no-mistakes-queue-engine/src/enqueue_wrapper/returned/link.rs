use super::{Field, HashMap, Name, ProducerBinding, Reference};
use crate::extract_model::{
    wrapper::{Queue, WrapperSite},
    FileFacts, JobOptionEvidence, LocalQueue,
};
use crate::factory_resolve::follow::{lookup, lookup_export, Want};
use crate::{follow_export, ExportEnd, FollowKind, PathRemapper};
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::path::{Path, PathBuf};

type Files = HashMap<PathBuf, FileFacts>;

pub(in crate::enqueue_wrapper) fn target<R: ImportResolverFacade>(
    files: &Files,
    resolver: &R,
    remapper: &dyn PathRemapper,
    path: &Path,
    index: usize,
    wrapper: &mut WrapperSite,
) -> Option<()> {
    let file = files.get(path)?;
    let Some(call) = file.returned.calls.get(&index) else {
        return Some(());
    };
    let (owner, key) = match &call.factory {
        Reference::Local(at) => (path.to_owned(), *at),
        Reference::Imported(local) => {
            let import = file.imports.iter().find(|item| item.local == *local)?;
            let (source, imported) = (&import.source, &import.imported);
            let module = remapper.remap(&resolver.resolve(source, path)?)?;
            let ExportEnd::Origin(origin) = follow_export(
                files,
                resolver,
                remapper,
                &module,
                imported,
                FollowKind::Value,
            )
            .end?
            else {
                return None;
            };
            let key = *files
                .get(&origin.file)?
                .returned
                .exports
                .get(&origin.binding)?;
            (origin.file, key)
        }
    };
    let definition = files.get(&owner)?;
    let factory = definition.returned.definitions.get(&key)?;
    let fallback = |field: &Field| call.closed && !call.properties.contains_key(&field.key);
    let queue = if fallback(&factory.queue) {
        factory
            .queue
            .fallback
            .as_ref()
            .and_then(|v| v.queue.clone())
            .and_then(|binding| {
                if owner == path {
                    return Some(binding);
                }
                let name = match binding {
                    ProducerBinding::Named(local) => {
                        lookup(files, resolver, remapper, &owner, &local, Want::Queue)
                    }
                    ProducerBinding::Local(at) => match definition.queue_declarations.get(&at)? {
                        LocalQueue::Known(name) => Some(name.clone()),
                        LocalQueue::ImportedQueue(local) => {
                            lookup(files, resolver, remapper, &owner, local, Want::Queue)
                        }
                        LocalQueue::ImportedName(_) => None,
                    },
                    _ => None,
                };
                name.map(ProducerBinding::QueueName)
            })
    } else {
        call.properties
            .get(&factory.queue.key)
            .and_then(|v| v.queue.clone())
    };
    wrapper.target.queue = queue.map_or(Queue::Unknown, Queue::Binding);
    let (job, source) = if fallback(&factory.job) {
        (factory.job.fallback.as_ref(), owner.as_path())
    } else {
        (call.properties.get(&factory.job.key), path)
    };
    wrapper.target.job = job.and_then(|value| match value.job.as_ref()? {
        Name::Import { local, .. } => {
            let import = files
                .get(source)?
                .imports
                .iter()
                .find(|item| item.local == *local)?;
            lookup_export(
                files,
                resolver,
                remapper,
                source,
                &import.source,
                &import.imported,
                Want::JobName,
            )
            .map(Name::Literal)
        }
        literal => Some(literal.clone()),
    });
    // An unknown captured name must not turn into a synthetic dynamic job
    // matching every worker on the queue during test selection.
    if wrapper.target.job.is_none() {
        wrapper.target.queue = Queue::Unknown;
    }
    wrapper.raw_job.clone_from(&factory.job.key);
    if factory.options {
        wrapper.options.evidence = JobOptionEvidence::open();
        wrapper.priority = crate::extract_model::EnqueuePriority::Dynamic;
    }
    Some(())
}
