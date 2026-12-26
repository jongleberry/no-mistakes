use crate::extract::ProducerSite;
use crate::extract_model::{OrderingKey, QueueLibrary};
use crate::graph_model::{dedup_sorted, CheckFinding, InternalProducer, InternalWorker};
use crate::source::relative_string;
use crate::types::{Diagnostic, DiagnosticKind, JobKey, Severity};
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
    tests: &dyn crate::TestScopeMatcher,
) -> (Vec<CheckFinding>, Vec<Diagnostic>) {
    let mut groups: ModuleGroups<'_> = BTreeMap::new();
    let mut configured_groups = BTreeSet::new();
    let mut unresolved_sweeps = Vec::new();
    for worker in workers {
        let path = &worker.site.file;
        if worker.site.sweep_calls.is_empty() || tests.is_match(root, path) {
            continue;
        }
        for sweep in &worker.site.sweep_calls {
            if sweep.origin_unresolved {
                if note_in_scope(root, worker, &sweep.case, producers, tests) {
                    unresolved_sweeps.push((path, sweep));
                }
                continue;
            }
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
                for producer in producers.get(&job).into_iter().flatten() {
                    if !producer_supports_ordering(producer) {
                        continue;
                    }
                    let site = &producer.site;
                    let Some(key) = &site.ordering_key else {
                        continue;
                    };
                    if tests.is_match(root, &site.file)
                        || !crate::file_scope::policy_producer_in_scope(root, producer, tests)
                    {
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
    let configured_exports: BTreeSet<&str> = configured_groups
        .iter()
        .map(|(_, export)| *export)
        .collect();
    let diagnostics = dedup_sorted(
        unresolved_sweeps
            .into_iter()
            .filter(|(_, sweep)| {
                sweep.configured
                    || sweep.matches_configured_name
                    || sweep
                        .unresolved_exports
                        .iter()
                        .any(|name| configured_exports.contains(name.as_str()))
            })
            .map(|(path, sweep)| Diagnostic {
                kind: DiagnosticKind::PolicyAbstention,
                severity: Severity::Warning,
                file: relative_string(root, path),
                line: sweep.line,
                message: format!(
                    "single-flight-ordering was not judged for `{}#{}` because its defining export did not resolve",
                    sweep.module, sweep.export
                ),
            })
            .collect(),
    );
    let findings = groups
        .into_iter()
        .filter(|(key, _)| configured_groups.contains(key))
        .filter_map(|((_, export), (module, sites))| finding(root, module, export, sites))
        .collect();
    (findings, diagnostics)
}

/// The finding is reported at a producer and its "was not judged" note at the
/// worker, so either of the two in scope keeps the note.
fn note_in_scope(
    root: &Path,
    worker: &InternalWorker,
    case: &str,
    producers: &HashMap<JobKey, Vec<&InternalProducer>>,
    scope: &dyn crate::TestScopeMatcher,
) -> bool {
    crate::file_scope::policy_in_scope(root, &worker.site.file, crate::QueueSide::Workers, scope)
        || worker
            .job_keys()
            .into_iter()
            .filter(|(job, _)| job.job == case)
            .filter_map(|(job, _)| producers.get(&job))
            .flatten()
            .any(|producer| crate::file_scope::policy_producer_in_scope(root, producer, scope))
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

fn producer_supports_ordering(producer: &InternalProducer) -> bool {
    producer.library != Some(QueueLibrary::BullMq)
}

#[cfg(test)]
#[path = "report_tests.rs"]
mod report_tests;
