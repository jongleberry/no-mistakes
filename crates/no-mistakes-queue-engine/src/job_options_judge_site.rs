use super::super::defaults_index::DefaultsIndex;
use super::{NotJudgedScope, Note, NoteBody, QueueIdentity};
use crate::extract_model::{JobOptionFinding, JobOptionSite, ProducerBinding, RequiredJobOptions};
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
    index: &DefaultsIndex,
) -> Option<Note> {
    if site.source == crate::facts::wrapper::OptionSource::Body {
        return None;
    }
    let unnamed = index.unnamed_queue(site);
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
        unnamed.map(Ok).or_else(|| index.lookup_evidence(site))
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
        Some(message) if !absent.is_empty() => NoteBody::NotJudged {
            message,
            scope: if message == CALL_OPEN {
                NotJudgedScope::PerCall
            } else {
                queue_identity(path, site, index)
            },
        },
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

fn queue_identity(path: &Path, site: &JobOptionSite, defaults: &DefaultsIndex) -> NotJudgedScope {
    if let (Some(file), Some(name)) = (&site.queue_file, &site.queue_name) {
        if let Some(decl) = site
            .declaration
            .filter(|_| defaults.has_multiple_in_file(file, name))
        {
            return NotJudgedScope::Queue(QueueIdentity::Declared(file.clone(), decl));
        }
        return NotJudgedScope::Queue(QueueIdentity::Named(file.clone(), name.clone()));
    }
    if let Some(name) = &site.queue_name {
        return NotJudgedScope::Queue(QueueIdentity::AmbiguousName(name.clone()));
    }
    if let Some((file, decl)) = &site.unnamed_queue {
        return NotJudgedScope::Queue(QueueIdentity::Declared(file.clone(), *decl));
    }
    let binding = match &site.binding {
        Some(ProducerBinding::Named(name)) => name.clone(),
        Some(ProducerBinding::Local(decl)) => format!("local:{decl}"),
        Some(ProducerBinding::Flow(name)) => format!("flow:{name}"),
        Some(ProducerBinding::QueueName(name)) => format!("queue:{name}"),
        Some(ProducerBinding::Unknown) | None => return NotJudgedScope::PerCall,
    };
    NotJudgedScope::Queue(QueueIdentity::Unresolved(path.to_path_buf(), Some(binding)))
}
