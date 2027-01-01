use crate::extract::FileFacts;
use crate::extract_model::EnqueuePriority;
use crate::graph_model::{CheckFinding, InternalProducer};
use crate::source::relative_string;
use crate::types::{Diagnostic, DiagnosticKind, QueueKey, Severity};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[path = "priority_flow.rs"]
mod flow;

use flow::{flow_queue_definitions, opaque_queues, resolved_flow_queue};

pub(super) fn mixed_priority_findings(
    root: &Path,
    producers: &[InternalProducer],
    facts: &HashMap<PathBuf, FileFacts>,
    test_scope: &dyn crate::TestScopeMatcher,
    diagnostics: &mut Vec<Diagnostic>,
) -> Vec<CheckFinding> {
    let producers = producers
        .iter()
        .filter(|producer| !test_scope.is_match(root, &producer.site.file))
        .collect::<Vec<_>>();
    let flow_queues = flow_queue_definitions(root, facts, &producers, test_scope);
    let opaque = opaque_queues(root, facts, &flow_queues, test_scope);
    let mut groups: HashMap<QueueKey, Vec<&InternalProducer>> = HashMap::new();
    for producer in producers {
        let Some(queue) = producer.queue.as_ref() else {
            continue;
        };
        let definition = if facts.contains_key(&producer.site.file) {
            flow_queues.get(queue.queue_name.as_str()).copied()
        } else {
            None
        };
        let Some(queue) = resolved_flow_queue(queue, definition) else {
            diagnostics.push(Diagnostic {
                severity: Severity::Warning,
                file: relative_string(root, &producer.site.file),
                line: producer.site.line,
                message: format!(
                    "mixed-priority was not judged for queue {:?} because the flow queue has multiple definition files",
                    queue.queue_name
                ),
                kind: DiagnosticKind::CheckAbstention,
            });
            continue;
        };
        groups.entry(queue).or_default().push(producer);
    }
    let mut findings = Vec::new();
    for (queue, group) in groups {
        if opaque.contains(&queue) {
            continue;
        }
        findings.extend(report_queue(root, &queue, &group));
    }
    findings
}

#[derive(Clone, Copy)]
struct Place<'a> {
    file: &'a Path,
    line: usize,
    job: Option<&'a str>,
    // None means multiple known positive priorities at this call.
    priority: Option<EnqueuePriority>,
}

fn report_queue(root: &Path, queue: &QueueKey, group: &[&InternalProducer]) -> Vec<CheckFinding> {
    let mut plain = Vec::<Place>::new();
    let mut ranked = Vec::<Place>::new();
    let mut calls = HashMap::new();
    for producer in group {
        let site = &producer.site;
        let places = match site.priority {
            EnqueuePriority::Unprioritized => &mut plain,
            EnqueuePriority::Prioritized(_) => &mut ranked,
            EnqueuePriority::Dynamic => return Vec::new(),
        };
        // Count a scheduler once per side before selecting the minority. Keep only
        // details common to all alternatives on that side.
        if let Some(start) = site.scheduler_start {
            let key = (
                &site.file,
                start,
                site.priority == EnqueuePriority::Unprioritized,
            );
            let index = *calls.entry(key).or_insert(places.len());
            if let Some(place) = places.get_mut(index) {
                if place.priority != Some(site.priority) {
                    place.priority = None;
                }
                continue;
            }
        }
        places.push(Place {
            file: &site.file,
            line: site.line,
            job: site.job.as_deref(),
            priority: Some(site.priority),
        });
    }
    if plain.is_empty() || ranked.is_empty() {
        return Vec::new();
    }
    let mut findings = Vec::new();
    if plain.len() <= ranked.len() {
        findings.extend(emit(root, queue, &plain, &ranked));
    }
    if ranked.len() <= plain.len() {
        findings.extend(emit(root, queue, &ranked, &plain));
    }
    findings
}

fn emit(
    root: &Path,
    queue: &QueueKey,
    reported: &[Place<'_>],
    others: &[Place<'_>],
) -> Vec<CheckFinding> {
    let mut others = others.to_vec();
    others.sort_by_key(|p| (p.file, p.line, p.job));
    reported
        .iter()
        .map(|producer| CheckFinding {
            kind: "mixed-priority".to_string(),
            file: relative_string(root, producer.file),
            line: producer.line,
            queue_file: Some(relative_string(root, &queue.queue_file)),
            queue_name: Some(queue.queue_name.clone()),
            job: producer.job.map(str::to_owned),
            message: message(&queue.queue_name, producer, &others, root),
            severity: None,
        })
        .collect()
}

fn message(queue: &str, producer: &Place<'_>, others: &[Place<'_>], root: &Path) -> String {
    let (own, rest) = match producer.priority {
        Some(EnqueuePriority::Prioritized(value)) => {
            (format!("sets priority {value}"), "enqueue with priority 0")
        }
        None => (
            "sets a priority greater than 0".to_string(),
            "enqueue with priority 0",
        ),
        _ => (
            "enqueues with priority 0".to_string(),
            "set a priority greater than 0",
        ),
    };
    let names = others
        .iter()
        .map(|other| label(root, other))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "queue \"{queue}\" mixes priority 0 and priority > 0; this producer {own} while other producers {rest}: {names}"
    )
}

fn label(root: &Path, producer: &Place<'_>) -> String {
    let place = format!("{}:{}", relative_string(root, producer.file), producer.line);
    match (producer.job, producer.priority) {
        (Some(job), Some(EnqueuePriority::Prioritized(value))) => {
            format!("{place} ({job}, priority {value})")
        }
        (Some(job), _) => format!("{place} ({job})"),
        (None, Some(EnqueuePriority::Prioritized(value))) => format!("{place} (priority {value})"),
        (None, _) => place,
    }
}
