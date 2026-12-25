//! The findings that rest on what no other file contains.
use super::super::extract::FileFacts;
use super::super::extract_model::{JobOptionSite, LocalQueue, ProducerBinding, BOUND_DEFAULT};
use super::super::graph_model::CheckFinding;
use super::super::job_options::unbounded_on_call;
use super::super::relative_string;
use std::collections::{BTreeMap, BTreeSet, HashMap};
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
    /// `unbounded-job-retention`, by file and line, with the message of the part
    /// that holds whatever the defaults are.
    retention: BTreeMap<(String, usize), Option<String>>,
}

pub(super) enum Verdict {
    Holds,
    /// Only this message holds. The defaults can set the other options.
    HoldsInPart(String),
    Disprovable,
}

impl Disprovable {
    pub(super) fn new(root: &Path, facts: &HashMap<PathBuf, FileFacts>) -> Self {
        let mut found = Self::default();
        for (path, file) in facts {
            for site in file
                .job_option_sites
                .iter()
                .filter(|site| by_name(file, site))
            {
                let at = (relative_string(root, path), site.line);
                let kept = file
                    .unbounded_job_retention
                    .as_ref()
                    .and_then(|policy| unbounded_on_call(site, policy));
                // A finding names only its line, so two enqueues there must agree.
                found
                    .retention
                    .entry(at.clone())
                    .and_modify(|other| {
                        if *other != kept {
                            *other = None;
                        }
                    })
                    .or_insert(kept);
                found.options.insert(at);
            }
        }
        found
    }

    pub(super) fn judge(&self, finding: &CheckFinding) -> Verdict {
        let at = || (finding.file.clone(), finding.line);
        let disprovable = match finding.kind.as_str() {
            // Another enqueue with a computed priority or job name leaves the
            // queue unjudged.
            "mixed-priority" | "shared-queue-rate-limit" => true,
            "missing-job-option" => self.options.contains(&at()),
            "unbounded-job-retention" => match self.retention.get(&at()) {
                Some(Some(kept)) if *kept != finding.message => {
                    return Verdict::HoldsInPart(kept.clone());
                }
                kept => matches!(kept, Some(None)),
            },
            // The other side of the queue.
            kind => kind.starts_with("unmatched-"),
        };
        if disprovable {
            Verdict::Disprovable
        } else {
            Verdict::Holds
        }
    }
}

/// The enqueue only names its queue, so the `defaultJobOptions` can be in any
/// file. A second definition leaves them ambiguous. `export default new Queue()`
/// has no name that leads back to it, so it only gives its queue name too.
fn by_name(file: &FileFacts, site: &JobOptionSite) -> bool {
    match &site.binding {
        Some(ProducerBinding::Named(_)) => false,
        Some(ProducerBinding::Local(id)) => matches!(
            file.queue_declarations.get(id),
            Some(LocalQueue::ImportedQueue(name))
                if file.string_imports.get(name).is_some_and(|(_, export)| export == BOUND_DEFAULT)
        ),
        _ => true,
    }
}
