use crate::extract::ProducerSite;
use crate::extract_model::{FileFacts, OrderingKey, QueueLibrary};
use crate::graph_model::{CheckFinding, InternalProducer, InternalWorker};
use crate::source::relative_string;
use crate::types::JobKey;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

fn location(root: &Path, site: &ProducerSite) -> String {
    format!("{}:{}", relative_string(root, &site.file), site.line)
}

type Lane = (PathBuf, String, OrderingKey);
type LaneSites<'a> = BTreeMap<Lane, &'a ProducerSite>;
type ModuleGroups<'a> = BTreeMap<(&'a str, &'a str), (&'a str, LaneSites<'a>)>;

pub(crate) fn findings(
    root: &Path,
    producers: &HashMap<JobKey, Vec<&InternalProducer>>,
    workers: &[InternalWorker],
    facts: &HashMap<PathBuf, FileFacts>,
    tests: &dyn crate::TestScopeMatcher,
) -> Vec<CheckFinding> {
    let mut groups: ModuleGroups<'_> = BTreeMap::new();
    let mut configured_groups = BTreeSet::new();
    for worker in workers {
        let path = &worker.site.file;
        if worker.site.sweep_calls.is_empty() || tests.is_match(root, path) {
            continue;
        }
        for sweep in &worker.site.sweep_calls {
            let identity = if sweep.identity.is_empty() {
                sweep.module.as_str()
            } else {
                sweep.identity.as_str()
            };
            if sweep.configured {
                configured_groups.insert((identity, sweep.export.as_str()));
            }
            for (job, _) in worker.job_keys() {
                if sweep.case != job.job {
                    continue;
                }
                if !supports_ordering(facts, &job) {
                    continue;
                }
                for producer in producers.get(&job).into_iter().flatten() {
                    let site = &producer.site;
                    let Some(key) = &site.ordering_key else {
                        continue;
                    };
                    if tests.is_match(root, &site.file) {
                        continue;
                    }
                    let group = groups
                        .entry((identity, sweep.export.as_str()))
                        .or_insert_with(|| (sweep.module.as_str(), BTreeMap::new()));
                    group
                        .1
                        .entry((job.queue_file.clone(), job.queue_name.clone(), key.clone()))
                        .and_modify(|prev| {
                            if (&site.file, site.line) < (&prev.file, prev.line) {
                                *prev = site;
                            }
                        })
                        .or_insert(site);
                }
            }
        }
    }
    groups
        .into_iter()
        .filter(|(key, _)| configured_groups.contains(key))
        .filter_map(|((_, export), (module, sites))| finding(root, module, export, sites))
        .collect()
}

fn finding(root: &Path, module: &str, export: &str, sites: LaneSites<'_>) -> Option<CheckFinding> {
    let entries = sites.into_iter().collect::<Vec<_>>();
    for left in 0..entries.len() {
        for right in left + 1..entries.len() {
            let ((file_a, queue_a, a), first) = &entries[left];
            let ((file_b, queue_b, b), second) = &entries[right];
            if file_a != file_b || queue_a != queue_b || a.provably_disjoint(b) {
                let left_location = location(root, first);
                let right_location = location(root, second);
                let advice = if file_a == file_b && queue_a == queue_b {
                    "Use one ordering key for both enqueues."
                } else {
                    "Ordering keys are scoped to one queue. Use the same queue and ordering key for both enqueues."
                };
                let message = format!(
                    "{module}#{export} can run concurrently under ordering keys {} at {left_location} and {} at {right_location}. {advice}",
                    a.message_text(),
                    b.message_text(),
                );
                return Some(CheckFinding {
                    kind: "single-flight-ordering".into(),
                    file: relative_string(root, &first.file),
                    line: first.line,
                    queue_file: None,
                    queue_name: None,
                    job: None,
                    severity: None,
                    message,
                });
            }
        }
    }
    None
}

fn supports_ordering(facts: &HashMap<PathBuf, FileFacts>, job: &JobKey) -> bool {
    let Some(file) = facts.get(&job.queue_file) else {
        return true;
    };
    let mut proven_bullmq = false;
    for (declaration, queue) in &file.queue_declarations {
        let crate::extract_model::LocalQueue::Known(name) = queue else {
            continue;
        };
        if name != &job.queue_name {
            continue;
        }
        match file.queue_declaration_libraries.get(declaration) {
            Some(QueueLibrary::BullMq) => proven_bullmq = true,
            Some(QueueLibrary::GlideMq) | None => return true,
        }
    }
    !proven_bullmq
}

#[cfg(test)]
#[path = "report_tests.rs"]
mod report_tests;
