use crate::yaml_document::Document;
use std::collections::BTreeMap;

#[derive(Default)]
pub struct JobLocation {
    pub job_line: usize,
    pub runs_on_line: Option<usize>,
    pub services_line: Option<usize>,
}

pub struct WorkflowLocations {
    pub jobs_line: usize,
    jobs: BTreeMap<String, JobLocation>,
}

impl WorkflowLocations {
    pub fn collect(source: &str) -> Self {
        Document::parse_with_scalars(source)
            .as_ref()
            .map_or_else(Self::empty, Self::from_document)
    }

    fn empty() -> Self {
        Self {
            jobs_line: 1,
            jobs: BTreeMap::new(),
        }
    }

    pub fn from_document(document: &Document) -> Self {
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
                job_line: document.nodes[if document.is_alias(pair[1]) {
                    pair[1]
                } else {
                    pair[0]
                }]
                .line,
                ..JobLocation::default()
            };
            if !document.is_alias(pair[1]) {
                if let Some(runs_on) = document.field_line(pair[1], "runs-on") {
                    loc.runs_on_line = Some(runs_on);
                }
                if let Some(services) = document.field_line(pair[1], "services") {
                    loc.services_line = Some(services);
                }
            }
            locations.jobs.entry(job_id.to_owned()).or_insert(loc);
        }
        locations
    }

    pub fn job_line(&self, job_id: &str) -> usize {
        self.jobs
            .get(job_id)
            .map_or(self.jobs_line, |loc| loc.job_line)
    }

    pub fn runs_on_line(&self, job_id: &str) -> usize {
        self.jobs
            .get(job_id)
            .and_then(|loc| loc.runs_on_line)
            .unwrap_or_else(|| self.job_line(job_id))
    }

    pub fn services_line(&self, job_id: &str) -> usize {
        self.jobs
            .get(job_id)
            .and_then(|loc| loc.services_line)
            .unwrap_or_else(|| self.job_line(job_id))
    }

    pub fn step_uses_line(
        document: &Document,
        job_id: usize,
        steps_id: usize,
        step_index: usize,
    ) -> usize {
        [job_id, steps_id, step_index]
            .into_iter()
            .find(|&id| document.is_alias(id))
            .map(|id| document.nodes[id].line)
            .or_else(|| document.field_line(step_index, "uses"))
            .or_else(|| document.node_line(step_index))
            .unwrap_or(1)
    }
}

#[cfg(test)]
mod tests;
