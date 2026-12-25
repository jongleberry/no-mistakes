use super::super::extract_model::{FileFacts, JobOptionFinding};
use super::defaults_index::index_defaults;
use super::retention;
use std::collections::HashMap;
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
                if let Some(note) = site::judge_site(path, site, policy, &covered, &defaults) {
                    notes.push(note);
                }
            }
        }
    }
    for note in notes {
        let file = facts.get_mut(&note.path).unwrap();
        match note.body {
            NoteBody::Abstention(message) => file.check_abstentions.push((note.line, message)),
            NoteBody::NotJudged(message) => file.policy_notes.push((note.line, message)),
            NoteBody::Satisfied(message) => file.diagnostics.push((note.line, message.to_string())),
            NoteBody::Finding(finding) => file.job_option_findings.push(finding),
        }
    }
}

struct Note {
    path: PathBuf,
    line: usize,
    body: NoteBody,
}

enum NoteBody {
    Abstention(&'static str),
    NotJudged(&'static str),
    /// Part of the call is unknown, but every required key is set.
    Satisfied(&'static str),
    Finding(JobOptionFinding),
}
