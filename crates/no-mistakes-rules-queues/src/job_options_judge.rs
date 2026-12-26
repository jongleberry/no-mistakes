use super::super::extract_model::{FileFacts, JobOptionFinding};
use super::defaults_index::index_defaults;
use super::retention;
use crate::source::relative_string;
use crate::types::DiagnosticKind;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

#[path = "job_options_judge_site.rs"]
mod site;

const RETENTION_DEFAULT_OPEN: &str =
    "unbounded-job-retention was not judged for a required defaultJobOptions value because it is not statically known";

pub(crate) fn judge_into_facts(
    root: &Path,
    facts: &mut HashMap<PathBuf, FileFacts>,
    test_scope: &dyn crate::TestScopeMatcher,
) {
    let any_required = facts
        .values()
        .any(|file| file.required_job_options.is_some());
    // Stamping applies the selected retention policy to every file for this root.
    let retention = facts
        .values()
        .find_map(|file| file.unbounded_job_retention.as_ref());
    if !any_required && retention.is_none() {
        return;
    }
    let allow = retention.and_then(|policy| policy.allow_globset());
    let defaults = index_defaults(facts);
    let mut notes = Vec::new();
    for (path, file) in facts.iter() {
        if test_scope.is_match(root, path) {
            continue;
        }
        let allowance =
            crate::boundary::Allowance::new(root, path, allow.as_ref(), test_scope, |audit| {
                &audit.retention
            });
        let retention_policy = file.unbounded_job_retention.as_ref();
        if let Some(retention_policy) = retention_policy {
            let warn = |line| {
                notes.push(Note {
                    path: path.clone(),
                    line,
                    body: NoteBody::Abstention(RETENTION_DEFAULT_OPEN),
                });
            };
            for note in
                retention::judge_file_defaults(path, file, retention_policy, &allowance, warn)
            {
                notes.push(Note {
                    path: note.path,
                    line: note.finding.line,
                    body: NoteBody::Finding(note.finding),
                });
            }
        }
        let covered = retention::covered_keys(retention_policy, &allowance);
        for site in &file.job_option_sites {
            if let Some(retention_policy) = retention_policy {
                let judgment =
                    retention::judge_site(path, site, retention_policy, &allowance, &defaults);
                if let Some(note) = judgment.finding {
                    notes.push(Note {
                        path: note.path,
                        line: note.finding.line,
                        body: NoteBody::Finding(note.finding),
                    });
                }
                for message in judgment.abstentions.into_iter().flatten() {
                    notes.push(Note {
                        path: path.clone(),
                        line: site.line,
                        body: NoteBody::Abstention(message),
                    });
                }
            }
            if let Some(policy) = &file.required_job_options {
                // A key that both policies name is left to the other one only where
                // that one judges the call.
                let covered = match retention::judges(path, site, &defaults) {
                    true => covered.as_slice(),
                    false => &[],
                };
                if let Some(note) = site::judge_site(path, site, policy, covered, &defaults) {
                    notes.push(note);
                }
            }
        }
    }
    let mut by_queue: BTreeMap<(QueueIdentity, &'static str), (PathBuf, usize)> = BTreeMap::new();
    for note in notes {
        match note.body {
            NoteBody::Abstention(message) => {
                facts.get_mut(&note.path).unwrap().policy_notes.push((
                    note.line,
                    message,
                    DiagnosticKind::PolicyAbstention,
                ));
            }
            NoteBody::NotJudged {
                message,
                scope: NotJudgedScope::PerCall,
            } => {
                facts.get_mut(&note.path).unwrap().policy_notes.push((
                    note.line,
                    message,
                    DiagnosticKind::PolicyNote,
                ));
            }
            NoteBody::NotJudged {
                message,
                scope: NotJudgedScope::Queue(identity),
            } => {
                if !crate::file_scope::policy_in_scope(
                    root,
                    &note.path,
                    crate::QueueSide::Enqueues,
                    test_scope,
                ) {
                    continue;
                }
                let candidate = (relative_string(root, &note.path), note.line);
                by_queue
                    .entry((identity, message))
                    .and_modify(|existing| {
                        let current = (relative_string(root, &existing.0), existing.1);
                        if candidate < current {
                            *existing = (note.path.clone(), note.line);
                        }
                    })
                    .or_insert((note.path, note.line));
            }
            NoteBody::Satisfied(message) => {
                facts
                    .get_mut(&note.path)
                    .unwrap()
                    .diagnostics
                    .push((note.line, message.to_string()));
            }
            NoteBody::Finding(finding) => {
                facts
                    .get_mut(&note.path)
                    .unwrap()
                    .job_option_findings
                    .push(finding);
            }
        }
    }
    for ((_, message), (path, line)) in by_queue {
        facts.get_mut(&path).unwrap().policy_notes.push((
            line,
            message,
            DiagnosticKind::PolicyNote,
        ));
    }
}

struct Note {
    path: PathBuf,
    line: usize,
    body: NoteBody,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(super) enum QueueIdentity {
    Named(PathBuf, String),
    AmbiguousName(String),
    Declared(PathBuf, u32),
    Unresolved(PathBuf, Option<String>),
}

pub(super) enum NotJudgedScope {
    PerCall,
    Queue(QueueIdentity),
}

enum NoteBody {
    Abstention(&'static str),
    NotJudged {
        message: &'static str,
        scope: NotJudgedScope,
    },
    /// Part of the call is unknown, but every required key is set.
    Satisfied(&'static str),
    Finding(JobOptionFinding),
}
