use super::{Field, HashMap, Name, ProducerBinding, Reference};
use crate::extract_model::{
    wrapper::{Queue, WrapperSite},
    FileFacts,
};
use crate::factory_resolve::follow::{lookup_export, Want};
use crate::{follow_export, ExportEnd, FollowKind, PathRemapper};
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::path::{Path, PathBuf};

type Files = HashMap<PathBuf, FileFacts>;

pub(in crate::enqueue_wrapper) fn target<R: ImportResolverFacade>(
    files: &Files,
    resolver: &R,
    remapper: &dyn PathRemapper,
    path: &Path,
    call: &super::Invocation,
) -> Option<WrapperSite> {
    let (owner, key) = match &call.factory {
        Reference::Local(at) => (path.to_owned(), *at),
        Reference::Imported(local) => {
            let import = files
                .get(path)?
                .imports
                .iter()
                .find(|item| item.local == *local)?;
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
    let mut library = None;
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
                library = crate::graph_resolution::binding_queue_library(
                    files, resolver, remapper, &owner, definition, &binding,
                );
                let name = super::senders::queue_name(files, resolver, remapper, &owner, &binding);
                name.map(ProducerBinding::QueueName)
            })
    } else {
        call.properties
            .get(&factory.queue.key)
            .and_then(|v| v.queue.clone())
    };
    let mut queue = queue.map_or(Queue::Unknown, Queue::Binding);
    let (job, source) = if fallback(&factory.job) {
        (factory.job.fallback.as_ref(), owner.as_path())
    } else {
        (call.properties.get(&factory.job.key), path)
    };
    let job = job.and_then(|value| match value.job.as_ref()? {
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
    if job.is_none() {
        queue = Queue::Unknown;
    }
    let mut wrapper = WrapperSite {
        library,
        tokens: factory.tokens.clone(),
        target: crate::extract_model::wrapper::Target { queue, job },
        options: crate::extract_model::JobOptionSite {
            line: call.line,
            binding: None,
            queue_name: None,
            queue_file: None,
            declaration: None,
            ambiguous_defaults: false,
            unnamed_queue: None,
            job: None,
            source: crate::facts::wrapper::OptionSource::Sender,
            evidence: factory.options.clone(),
        },
        checks: factory.checks.clone(),
        worker_index: call.worker_index,
        raw_job: factory
            .coverage
            .raw_job
            .clone()
            .unwrap_or_else(|| factory.job.key.clone()),
        priority: factory
            .coverage
            .priority
            .unwrap_or(crate::facts::EnqueuePriority::Dynamic),
        ordering_key: factory.coverage.ordering_key.clone(),
        dedup: factory.coverage.dedup,
        current_case: None,
    };
    super::context::apply(&mut wrapper, call.context.as_deref());
    Some(wrapper)
}
