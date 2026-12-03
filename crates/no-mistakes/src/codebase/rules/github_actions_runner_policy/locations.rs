use crate::codebase::yaml_document::Document;
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct JobLocation {
    pub(super) job_line: usize,
    pub(super) runs_on_line: Option<usize>,
    pub(super) services_line: Option<usize>,
    pub(super) step_uses_lines: BTreeMap<usize, usize>,
}

pub(super) struct WorkflowLocations {
    pub(super) jobs_line: usize,
    jobs: BTreeMap<String, JobLocation>,
}

impl WorkflowLocations {
    #[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
    pub(super) fn collect(source: &str) -> Self {
        Document::parse_with_scalars(source)
            .as_ref()
            .map_or_else(Self::empty, Self::from_document)
    }

    fn empty() -> Self {
        Self { jobs_line: 1, jobs: BTreeMap::new() }
    }

    pub(super) fn from_document(document: &Document) -> Self {
        let mut locations = Self::empty();
        let Some((jobs_key, jobs_val)) = document
            .roots()
            .first()
            .and_then(|&root| document.field_pair(root, "jobs"))
        else {
            return locations;
        };
        locations.jobs_line = document.nodes[jobs_key].line;
        let Some(jobs) = document.mapping(jobs_val) else {
            return locations;
        };
        for pair in jobs.as_chunks::<2>().0 {
            let Some(job_id) = document.scalar_or_primitive(pair[0]) else {
                continue;
            };
            let mut loc = JobLocation {
                job_line: document.nodes[pair[0]].line,
                ..JobLocation::default()
            };
            if let Some(runs_on) = document.field_line(pair[1], "runs-on") {
                loc.runs_on_line = Some(runs_on);
            }
            if let Some(services) = document.field_line(pair[1], "services") {
                loc.services_line = Some(services);
            }
            if let Some(steps_id) = document.field(pair[1], "steps") {
                if let Some(steps) = document.sequence(steps_id) {
                    for (index, &step_id) in steps.iter().enumerate() {
                        let line = document
                            .field_line(step_id, "uses")
                            .or_else(|| document.node_line(step_id))
                            .unwrap_or(loc.job_line);
                        loc.step_uses_lines.insert(index, line);
                    }
                }
            }
            locations.jobs.insert(job_id.to_owned(), loc);
        }
        locations
    }

    pub(super) fn job_line(&self, job_id: &str) -> usize {
        self.jobs
            .get(job_id)
            .map_or(self.jobs_line, |loc| loc.job_line)
    }

    pub(super) fn runs_on_line(&self, job_id: &str) -> usize {
        self.jobs
            .get(job_id)
            .and_then(|loc| loc.runs_on_line)
            .unwrap_or_else(|| self.job_line(job_id))
    }

    pub(super) fn services_line(&self, job_id: &str) -> usize {
        self.jobs
            .get(job_id)
            .and_then(|loc| loc.services_line)
            .unwrap_or_else(|| self.job_line(job_id))
    }

    pub(super) fn step_uses_line(&self, job_id: &str, index: usize) -> usize {
        self.jobs
            .get(job_id)
            .and_then(|loc| loc.step_uses_lines.get(&index).copied())
            .unwrap_or_else(|| self.job_line(job_id))
    }
}
