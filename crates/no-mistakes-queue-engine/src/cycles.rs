use crate::graph_model::{CheckFinding, InternalProducer, InternalWorker};
use crate::source::relative_string;
use crate::types::{Diagnostic, DiagnosticKind, Severity};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

type Outgoing<'a> = BTreeMap<String, BTreeMap<String, (&'a Path, usize)>>;

pub(super) fn queue_cycles(
    root: &Path,
    producers: &[InternalProducer],
    workers: &[InternalWorker],
    test_scope: &dyn crate::TestScopeMatcher,
) -> Vec<CheckFinding> {
    let workers_by_index = workers_by_file_index(workers);
    let mut outgoing = Outgoing::new();
    for producer in producers {
        if test_scope.is_match(root, &producer.site.file) {
            continue;
        }
        let Some(target) = &producer.queue else {
            continue;
        };
        let Some(index) = producer.site.worker_index else {
            continue;
        };
        let Some(worker) = workers_by_index.get(&(producer.site.file.as_path(), index)) else {
            continue;
        };
        if test_scope.is_match(root, &worker.site.file)
            || !crate::file_scope::worker_in_scope(root, worker, test_scope)
        {
            continue;
        }
        let Some(source) = &worker.queue else {
            continue;
        };
        if source.queue_name == target.queue_name {
            continue;
        }
        // Only workers producing this edge can anchor a cycle that starts with it.
        let site = (worker.site.file.as_path(), worker.site.line);
        let origin = outgoing
            .entry(source.queue_name.clone())
            .or_default()
            .entry(target.queue_name.clone())
            .or_insert(site);
        *origin = (*origin).min(site);
    }
    let mut cycles = BTreeSet::new();
    for start in outgoing.keys() {
        walk(start, &outgoing, &mut Vec::new(), &mut cycles);
    }
    cycles
        .into_iter()
        .map(|cycle| {
            let name = &cycle[0];
            let (file, line) = outgoing[name][&cycle[1]];
            let cycle = cycle.join(" -> ");
            CheckFinding {
                kind: "queue-cycle".to_string(),
                file: relative_string(root, file),
                line,
                queue_file: None,
                queue_name: Some(name.to_string()),
                job: None,
                message: format!(
                    "queue cycle {cycle} has no declared terminator; review it before shipping"
                ),
                severity: None,
            }
        })
        .collect()
}

pub(super) fn self_dedup_findings(
    root: &Path,
    producers: &[InternalProducer],
    workers: &[InternalWorker],
    facts: &HashMap<std::path::PathBuf, crate::facts::FileFacts>,
    test_scope: &dyn crate::TestScopeMatcher,
) -> (Vec<CheckFinding>, Vec<Diagnostic>) {
    let workers_by_index = workers_by_file_index(workers);
    let mut checks = Vec::new();
    let mut diagnostics = Vec::new();
    for producer in producers {
        let site = &producer.site;
        if !site.self_dedup || test_scope.is_match(root, &site.file) {
            continue;
        }
        // Reassigned receivers lose their job and queue together in take_possible.
        // They still need the unresolved-queue note below.
        if !site.possible {
            let Some(job) = &site.job else {
                continue;
            };
            if let Some(case) = &site.dedup_case {
                match case.matches(job, facts.get(&site.file)) {
                    Some(true) => {}
                    Some(false) => continue,
                    None => {
                        diagnostics.push(Diagnostic {
                            kind: DiagnosticKind::CheckAbstention,
                            severity: Severity::Warning,
                            file: relative_string(root, &site.file),
                            line: site.line,
                            message: "self-dedup enqueue was not judged because the job name switch label did not resolve".to_string(),
                        });
                        continue;
                    }
                }
            }
        }
        let worker = producer.site.worker_index.and_then(|index| {
            workers_by_index
                .get(&(producer.site.file.as_path(), index))
                .copied()
        });
        let queues = (
            worker.and_then(|worker| worker.queue.as_ref()),
            producer.queue.as_ref(),
        );
        if let (Some(source), Some(target)) = queues {
            if source.queue_name == target.queue_name {
                checks.push(CheckFinding {
                    kind: "self-dedup-enqueue".to_string(),
                    file: relative_string(root, &producer.site.file),
                    line: producer.site.line,
                    queue_file: Some(relative_string(root, &source.queue_file)),
                    queue_name: Some(source.queue_name.clone()),
                    job: producer.site.job.clone(),
                    message: "enqueue of the active job reuses its deduplication id or job id, so the queue drops the add while that job is active".to_string(),
                    severity: None,
                });
            }
            continue;
        }
        diagnostics.push(Diagnostic {
            kind: DiagnosticKind::CheckAbstention,
            severity: Severity::Warning,
            file: relative_string(root, &producer.site.file),
            line: producer.site.line,
            message: "self-dedup enqueue was not judged because the worker queue or the target queue did not resolve".to_string(),
        });
    }
    (checks, diagnostics)
}

fn workers_by_file_index(workers: &[InternalWorker]) -> HashMap<(&Path, usize), &InternalWorker> {
    // `worker_index` is the ordinal in a file's `FileFacts::workers` vector.
    // Producer and worker resolution both flatten the same facts map in the
    // same per-file order, so counting workers per file reconstructs that ordinal.
    let mut counts: HashMap<&Path, usize> = HashMap::new();
    let mut out = HashMap::new();
    for worker in workers {
        let index = counts.entry(worker.site.file.as_path()).or_default();
        out.insert((worker.site.file.as_path(), *index), worker);
        *index += 1;
    }
    out
}

fn walk(
    node: &str,
    outgoing: &Outgoing<'_>,
    path: &mut Vec<String>,
    cycles: &mut BTreeSet<Vec<String>>,
) {
    if let Some(index) = path.iter().position(|name| name == node) {
        let mut cycle = path[index..].to_vec();
        // Keep the names separate until rendering, even when a name contains " -> ".
        if let Some((offset, _)) = cycle.iter().enumerate().min_by_key(|(_, name)| *name) {
            cycle.rotate_left(offset);
            cycle.push(cycle[0].clone());
            cycles.insert(cycle);
        }
        return;
    }
    path.push(node.to_string());
    if let Some(nexts) = outgoing.get(node) {
        for next in nexts.keys() {
            walk(next, outgoing, path, cycles);
        }
    }
    path.pop();
}

#[cfg(test)]
#[path = "cycles_tests.rs"]
mod tests;
