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
    let extracted = facts
        .iter_mut()
        .filter(|(_, file)| !file.enqueue_wrappers.is_empty())
        .map(|(path, file)| (path.clone(), std::mem::take(&mut file.enqueue_wrappers)))
        .collect::<Vec<_>>();
    for (path, wrappers) in extracted {
        for (index, mut wrapper) in wrappers.into_iter().enumerate() {
            if super::returned::target(facts, resolver, remapper, &path, index, &mut wrapper)
                .is_none()
            {
                continue;
            }
            let (binding, job) = target(facts, resolver, remapper, &path, &wrapper.target);
            let file = facts
                .get_mut(&path)
                .expect("wrapper source has queue facts");
            if file.returned.calls.contains_key(&index) {
                if let Some(name) = &job {
                    file.returned.resolved.insert((
                        wrapper.options.line,
                        binding.clone(),
                        name.clone(),
                    ));
                }
            }
            publish(file, &path, wrapper, binding, job);
        }
    }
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

fn publish(
    file: &mut FileFacts,
    path: &Path,
    mut wrapper: WrapperSite,
    binding: ProducerBinding,
    job: Option<String>,
) {
    file.producers.push(ProducerSite {
        glide_only: false,
        file: path.to_path_buf(),
        line: wrapper.options.line,
        binding: binding.clone(),
        job: job.clone(),
        job_import: None,
        raw_job: Some(wrapper.raw_job),
        worker_index: wrapper.worker_index,
        ordering_key: None,
        possible: false,
        job_possible: false,
        scheduler_start: None,
        dedup_case: wrapper.current_case,
        self_dedup: wrapper.dedup,
        priority: wrapper.priority,
    });
    wrapper.options.binding = Some(binding.clone());
    wrapper.options.job = job.clone();
    file.job_option_sites.push(wrapper.options);
    for mut check in wrapper.checks {
        check.job = job.clone();
        file.job_id_sites.push((
            crate::extract_model::JobIdQueue::Named(binding.clone()),
            check,
        ));
    }
}
