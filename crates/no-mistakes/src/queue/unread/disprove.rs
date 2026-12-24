//! The findings that rest on what no other file contains.
use super::super::extract::FileFacts;
use super::super::extract_model::{JobOptionSite, ProducerBinding, RetentionValue};
use super::super::graph_model::CheckFinding;
use super::super::relative_string;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

/// Findings that a file which could not be read can disprove.
///
/// The other kinds rest only on code that was read. `queue-cycle`,
/// `self-dedup-enqueue` and `single-flight-ordering` join enqueues that exist,
/// and more code adds to them. `worker-rate-limit-per-process` follows one
/// receiver to its worker.
#[derive(Default)]
pub(super) struct Disprovable {
    /// `missing-job-option`, by file and line.
    options: BTreeSet<(String, usize)>,
    /// `unbounded-job-retention`, by file and line.
    retention: BTreeSet<(String, usize)>,
}

impl Disprovable {
    pub(super) fn new(root: &Path, facts: &HashMap<PathBuf, FileFacts>) -> Self {
        let mut found = Self::default();
        for (path, file) in facts {
            for site in file.job_option_sites.iter().filter(|site| by_name(site)) {
                let at = (relative_string(root, path), site.line);
                if !keeps_jobs(file, site) {
                    found.retention.insert(at.clone());
                }
                found.options.insert(at);
            }
        }
        found
    }

    pub(super) fn contains(&self, finding: &CheckFinding) -> bool {
        let at = || (finding.file.clone(), finding.line);
        match finding.kind.as_str() {
            // Another enqueue with a computed priority or job name leaves the
            // queue unjudged.
            "mixed-priority" | "shared-queue-rate-limit" => true,
            "missing-job-option" => self.options.contains(&at()),
            "unbounded-job-retention" => self.retention.contains(&at()),
            // The other side of the queue.
            kind => kind.starts_with("unmatched-"),
        }
    }
}

/// The enqueue only names its queue, so the `defaultJobOptions` can be in any
/// file. A second definition leaves them ambiguous.
fn by_name(site: &JobOptionSite) -> bool {
    !matches!(
        site.binding,
        Some(ProducerBinding::Named(_) | ProducerBinding::Local(_))
    )
}

/// The enqueue itself keeps jobs without a bound, whatever the defaults are.
fn keeps_jobs(file: &FileFacts, site: &JobOptionSite) -> bool {
    let policy = file.unbounded_job_retention.iter();
    policy
        .flat_map(|policy| &policy.require)
        .any(|&key| site.evidence.retention.get(key) == Some(RetentionValue::Unbounded))
}
