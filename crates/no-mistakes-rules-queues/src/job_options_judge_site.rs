use super::super::defaults_index::DefaultsIndex;
use super::{Note, NoteBody};
use crate::extract_model::{JobOptionFinding, JobOptionSite, RequiredJobOptions};
use std::collections::BTreeSet;
use std::path::Path;

const CALL_OPEN: &str =
    "job options were not judged because the options object is not statically known";
const DEFAULTS_OPEN: &str =
    "job options were not judged because defaultJobOptions is not statically known";
const DEFAULTS_AMBIGUOUS: &str =
    "job options were not judged because defaultJobOptions is ambiguous across multiple queue definitions";
const NAME_OPEN: &str = "job options were not judged because the queue name did not resolve";

pub(super) fn judge_site(
    path: &Path,
    site: &JobOptionSite,
    policy: &RequiredJobOptions,
    covered_by_retention: &[&str],
    defaults: &DefaultsIndex,
) -> Option<Note> {
    let unnamed = defaults.unnamed_queue(site);
    if site.binding.is_some() && site.queue_name.is_none() && unnamed.is_none() {
        return None;
    }
    let name_open = site.queue_name.is_none() && !policy.by_queue.is_empty();
    let required: Vec<&str> = if name_open {
        policy.for_any_queue().map(String::as_str).collect()
    } else {
        let keys = policy.for_queue(site.queue_name.as_deref());
        keys.iter().map(String::as_str).collect()
    };
    let missing = |present: &BTreeSet<String>| -> Vec<&str> {
        let absent = |key: &&str| !covered_by_retention.contains(key) && !present.contains(*key);
        required.iter().copied().filter(absent).collect()
    };
    let defaults = if site.ambiguous_defaults {
        Some(Err(()))
    } else {
        unnamed.map(Ok).or_else(|| defaults.lookup_evidence(site))
    };
    let mut present = site.evidence.keys.clone();
    if let Some(Ok(defaults)) = defaults {
        present.extend(defaults.keys.iter().cloned());
    }
    let absent = missing(&present);
    let doubt = if name_open {
        Some(NAME_OPEN)
    } else if required
        .iter()
        .all(|key| covered_by_retention.contains(key))
    {
        return None;
    } else if site.evidence.open {
        Some(CALL_OPEN)
    } else if missing(&site.evidence.keys).is_empty() {
        return None;
    } else {
        match defaults {
            Some(Err(())) => Some(DEFAULTS_AMBIGUOUS),
            Some(Ok(defaults)) if defaults.open => Some(DEFAULTS_OPEN),
            _ => None,
        }
    };
    let body = match doubt {
        Some(message) if !absent.is_empty() => NoteBody::NotJudged(message),
        // What is unknown cannot remove a key that is set. `queues check` still
        // lists the call on request, except for a queue it never listed.
        Some(message) if unnamed.is_none() => NoteBody::Satisfied(message),
        None if !absent.is_empty() => NoteBody::Finding(JobOptionFinding {
            kind: "missing-job-option".to_string(),
            line: site.line,
            queue_file: site.queue_file.clone(),
            queue_name: site.queue_name.clone(),
            job: site.job.clone(),
            message: format!("job options missing {}", absent.join(", ")),
        }),
        _ => return None,
    };
    Some(Note {
        path: path.to_path_buf(),
        line: site.line,
        body,
    })
}
