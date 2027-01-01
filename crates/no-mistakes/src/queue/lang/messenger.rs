use super::{
    cli_allows, matching_cluster, topic_identity, LanguageSites, QueueGlobMatchers, DEFAULT_CLUSTER,
};
use crate::codebase::lang_frontends::LangFactMap;
use crate::queue::{relative_string, Diagnostic, DiagnosticKind, ProjectReport, Severity};
use globset::GlobSet;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

#[derive(Default)]
pub(in crate::queue) struct Gaps {
    pub(in crate::queue) possible: crate::queue::graph_build::PossibleSites,
    notes: Vec<Diagnostic>,
    blocked: BTreeSet<(String, String, String)>,
    blocked_queue_jobs: BTreeSet<(String, String, String, String)>,
}

impl Gaps {
    pub(super) fn push_note(&mut self, note: Diagnostic) {
        self.notes.push(note);
    }

    pub(super) fn block_queue_job(
        &mut self,
        kind: &str,
        queue_file: String,
        queue_name: String,
        job: String,
    ) {
        self.blocked_queue_jobs
            .insert((kind.into(), queue_file, queue_name, job));
    }

    pub(in crate::queue) fn apply(&self, report: &mut ProjectReport) {
        if self.notes.is_empty() {
            return;
        }
        report.check.retain(|finding| {
            finding.job.as_ref().is_none_or(|job| {
                let by_file = self.blocked.contains(&(
                    finding.kind.clone(),
                    finding.file.clone(),
                    job.clone(),
                ));
                let by_queue = finding
                    .queue_file
                    .as_ref()
                    .zip(finding.queue_name.as_ref())
                    .is_some_and(|(qf, qn)| {
                        self.blocked_queue_jobs.contains(&(
                            finding.kind.clone(),
                            qf.clone(),
                            qn.clone(),
                            job.clone(),
                        ))
                    });
                !by_file && !by_queue
            })
        });
        report.diagnostics.extend(self.notes.iter().cloned());
        report.diagnostics.sort();
        report.diagnostics.dedup();
    }
}

// Only concrete dispatches selected by the queue globs can satisfy a handler.
// Project the signatures onto those jobs before building the shared queue graph.
pub(super) fn project(
    root: &Path,
    map: &LangFactMap,
    globs: &QueueGlobMatchers,
    filter: Option<&GlobSet>,
    sites: &mut LanguageSites,
) {
    let mut parents = BTreeMap::new();
    let mut opaque = BTreeSet::new();
    for file in map.files.values() {
        let Some(names) = &file.php_names else {
            continue;
        };
        for (name, ty) in &names.messenger {
            parents.insert((&file.package, name.as_str()), ty);
        }
        if names.unknown_dispatches.is_empty() && names.unknown_handlers.is_empty() {
            continue;
        }
        if !cli_allows(root, &file.path, filter) {
            continue;
        }
        for (lines, side, kind, what) in [
            (
                &names.unknown_dispatches,
                &globs.enqueues,
                "unmatched-worker",
                "dispatch",
            ),
            (
                &names.unknown_handlers,
                &globs.workers,
                "unmatched-producer",
                "handler",
            ),
        ] {
            let Some(cluster) = matching_cluster(root, &file.path, side, globs) else {
                continue;
            };
            for &line in lines {
                opaque.insert((
                    &file.package,
                    cluster.clone().unwrap_or_else(|| DEFAULT_CLUSTER.into()),
                    kind,
                ));
                sites.gaps.notes.push(Diagnostic {
                    severity: Severity::Warning,
                    file: relative_string(root, &file.path),
                    line,
                    kind: DiagnosticKind::MessengerGap,
                    message: format!(
                        "Cannot determine the Symfony Messenger {what} message type. {kind} cannot be judged for this queue."
                    ),
                });
            }
        }
    }
    let mut jobs = BTreeMap::<_, BTreeSet<String>>::new();
    for producer in &sites.producers {
        let Some(file) = map.files.get(&producer.site.file) else {
            continue;
        };
        let (Some(job), Some(raw), Some(queue)) =
            (&producer.site.job, &producer.site.raw_job, &producer.queue)
        else {
            continue;
        };
        let cluster = &queue.queue_name;
        if opaque.contains(&(&file.package, cluster.clone(), "unmatched-producer")) {
            sites.gaps.blocked.insert((
                "unmatched-producer".into(),
                relative_string(root, &file.path),
                job.clone(),
            ));
        }
        let prefix = job.strip_suffix(raw).unwrap_or_default();
        let mut pending = vec![raw.to_ascii_lowercase()];
        let mut seen = BTreeSet::new();
        while let Some(name) = pending.pop() {
            if !seen.insert(name.clone()) {
                continue;
            }
            jobs.entry((&file.package, format!("{prefix}{name}")))
                .or_default()
                .insert(job.clone());
            if let Some(ty) = parents.get(&(&file.package, name.as_str())) {
                pending.extend(ty.parent.iter().chain(&ty.interfaces).cloned());
            }
        }
    }
    for worker in &mut sites.workers {
        let Some(file) = map.files.get(&worker.site.file) else {
            continue;
        };
        let Some(queue) = &worker.queue else { continue };
        let mut handled = BTreeSet::new();
        for name in &worker.site.jobs {
            let (prefix, raw) = name.rsplit_once(':').unwrap_or(("", name.as_str()));
            let key = topic_identity(Some(prefix), &raw.to_ascii_lowercase());
            if let Some(concrete) = jobs.get(&(&file.package, key)) {
                handled.extend(concrete.iter().cloned());
            } else {
                handled.insert(name.clone());
            }
        }
        // Kafka sites are appended later, possibly from the same PHP file.
        // Block only the projected jobs the queue checker will actually report.
        if opaque.contains(&(&file.package, queue.queue_name.clone(), "unmatched-worker")) {
            let path = relative_string(root, &file.path);
            sites.gaps.blocked.extend(
                handled
                    .iter()
                    .map(|job| ("unmatched-worker".into(), path.clone(), job.clone())),
            );
        }
        worker.site.jobs = handled.into_iter().collect();
    }
}
