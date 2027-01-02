use super::{Name, Queue, Target, WrapperSite};
use crate::extract_model::{FileFacts, ProducerBinding, ProducerSite};
use crate::factory_resolve::follow::{lookup, Want};
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

pub(crate) fn resolve<R: ImportResolverFacade>(
    facts: &mut HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
) {
    // A const initialized by an imported call is only a candidate. Avoid
    // copying a file's shared facts until a definition actually matches.
    let mut templates = super::returned::senders::Templates::new();
    let mut pending = Vec::new();
    let has_factories = facts.values().any(|file| file.returned.has_definitions());
    for (path, file) in facts.iter() {
        for wrapper in &file.enqueue_wrappers {
            let (binding, job) = target(facts, resolver, remapper, path, &wrapper.target);
            pending.push((path.clone(), wrapper.clone(), binding, job, false));
        }
        if !has_factories {
            continue;
        }
        for call in &file.returned.calls {
            let Some(wrapper) = super::returned::target(facts, resolver, remapper, path, call)
            else {
                continue;
            };
            let (binding, job) = target(facts, resolver, remapper, path, &wrapper.target);
            if let Some(export) = &call.export {
                templates.insert((path.clone(), export.clone()), (wrapper, binding, job));
            } else {
                pending.push((path.clone(), wrapper, binding, job, true));
            }
        }
    }
    for (path, wrapper, binding, job, inferred) in pending {
        let file = facts
            .get_mut(&path)
            .expect("wrapper source has queue facts");
        publish(file, &path, wrapper, binding, job, inferred);
    }
    super::returned::senders::publish(facts, resolver, remapper, templates);
}

fn target<R: ImportResolverFacade>(
    facts: &HashMap<PathBuf, FileFacts>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
    path: &Path,
    target: &Target,
) -> (ProducerBinding, Option<String>) {
    let resolve_name = |name: &Name, stable: Want<'_>| match name {
        Name::Literal(value) => Some(value.clone()),
        Name::Import { local, property } => {
            let want = property.as_deref().map_or(stable, Want::Property);
            lookup(facts, resolver, remapper, path, local, want)
        }
    };
    let binding = match &target.queue {
        Queue::Unknown => ProducerBinding::Unknown,
        Queue::Name(name) => resolve_name(name, Want::StableName)
            .map_or(ProducerBinding::Unknown, ProducerBinding::QueueName),
        Queue::Binding(binding) => binding.clone(),
    };
    (
        binding,
        target
            .job
            .as_ref()
            .and_then(|name| resolve_name(name, Want::StableString)),
    )
}

pub(super) fn publish(
    file: &mut FileFacts,
    path: &Path,
    mut wrapper: WrapperSite,
    binding: ProducerBinding,
    job: Option<String>,
    inferred: bool,
) {
    if inferred {
        if wrapper.priority == crate::facts::EnqueuePriority::Dynamic {
            file.policy_notes.push((
                wrapper.options.line,
                "mixed-priority was not judged because a returned sender has an unknown priority",
                crate::types::DiagnosticKind::PolicyAbstention,
            ));
        }
        if wrapper.worker_index.is_some()
            && !wrapper.dedup
            && wrapper
                .tokens
                .iter()
                .any(|t| matches!(t, crate::facts::wrapper::Token::Unknown))
        {
            file.policy_notes.push((
                wrapper.options.line,
                "self-dedup-enqueue was not judged because a returned sender has an unknown deduplication key",
                crate::types::DiagnosticKind::PolicyAbstention,
            ));
        }
        if let Some(name) = &job {
            file.returned.resolved.insert(
                (wrapper.options.line, binding.clone(), name.clone()),
                wrapper.library,
            );
        }
    }
    file.producers.push(ProducerSite {
        glide_only: false,
        broadcast_publish: false,
        file: path.to_path_buf(),
        line: wrapper.options.line,
        binding: binding.clone(),
        job: job.clone(),
        job_import: None,
        raw_job: Some(wrapper.raw_job),
        worker_index: wrapper.worker_index,
        ordering_key: wrapper.ordering_key,
        possible: false,
        job_possible: false,
        scheduler_start: None,
        dedup_case: wrapper.current_case,
        self_dedup: wrapper.dedup,
        priority: wrapper.priority,
    });
    wrapper.options.binding = Some(binding.clone());
    wrapper.options.job = job.clone();
    let line = wrapper.options.line;
    file.job_option_sites.push(wrapper.options);
    for mut check in wrapper.checks {
        if inferred {
            check.line = line;
        }
        check.job = job.clone();
        file.job_id_sites.push((
            crate::extract_model::JobIdQueue::Named(binding.clone()),
            check,
        ));
    }
}
