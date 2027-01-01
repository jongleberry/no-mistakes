use crate::extract_model::WorkerSite;
use crate::types::DiagnosticKind;

/// Both check commands must surface uncertainty about publish delivery.
pub(crate) fn diagnostic_kind(affects_publish: bool) -> DiagnosticKind {
    if affects_publish {
        DiagnosticKind::CheckAbstention
    } else {
        DiagnosticKind::AnalysisNote
    }
}

/// A configured factory may conceal a BroadcastWorker even when its
/// constructor could not be identified.
pub(crate) fn unreadable_subscription(site: &WorkerSite) -> bool {
    (site.broadcast || site.broadcast_uncertain) && site.subjects_unreadable
}

pub(crate) fn accepts_subject(site: &WorkerSite, subject: &str) -> bool {
    if !site.broadcast {
        return true;
    }
    if site.subjects_unreadable {
        return false;
    }
    site.subjects.is_empty()
        || site
            .subjects
            .iter()
            .any(|pattern| match_subject(pattern, subject))
}

pub(crate) fn possibly_accepts_subject(site: &WorkerSite, subject: &str) -> bool {
    if unreadable_subscription(site) {
        return true;
    }
    accepts_subject(site, subject)
}

pub(crate) fn certainly_accepts_publish(site: &WorkerSite, subject: &str) -> bool {
    if site.broadcast_uncertain && !site.broadcast {
        return false;
    }
    accepts_subject(site, subject)
}

fn match_subject(pattern: &str, subject: &str) -> bool {
    let pattern_parts: Vec<_> = pattern.split('.').collect();
    let subject_parts: Vec<_> = subject.split('.').collect();
    for (index, token) in pattern_parts.iter().enumerate() {
        if *token == ">" {
            return index == pattern_parts.len() - 1 && index < subject_parts.len();
        }
        if index >= subject_parts.len() {
            return false;
        }
        if *token != "*" && *token != subject_parts[index] {
            return false;
        }
    }
    pattern_parts.len() == subject_parts.len()
}

#[cfg(test)]
#[path = "broadcast_tests.rs"]
mod tests;
