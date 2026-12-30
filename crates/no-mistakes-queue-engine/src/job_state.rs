use crate::extract_model::FileFacts;
pub(crate) use crate::extract_model::{JobStatePattern, JobStateSite};
use crate::graph_model::{CheckFinding, CheckSeverity};
use crate::graph_resolution::{local_queues, may_be_queue, resolved_binding};
use crate::source::relative_string;
use crate::types::{Diagnostic, DiagnosticKind, Severity};
use no_mistakes_rule_kernel::config::queues::QueuesTopLevelConfig;
use no_mistakes_ts_analysis::ts_resolver::ImportResolverFacade;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
#[path = "job_state_actions.rs"]
mod actions;
#[path = "job_state_expr.rs"]
mod expr;
#[path = "job_state_extract.rs"]
mod extract;
#[path = "job_state_item.rs"]
mod item;
#[path = "job_state_listing.rs"]
mod listing;
#[path = "job_state_stmts.rs"]
mod stmts;
pub(crate) use extract::collect;
const UNRESOLVED_RECEIVER_MESSAGE: &str =
    "job-state-as-record was not judged because the queue receiver did not resolve";
pub(crate) fn stamp(facts: &mut HashMap<PathBuf, FileFacts>, queues: &QueuesTopLevelConfig) {
    for file in facts.values_mut() {
        file.job_state_as_record
            .clone_from(&queues.job_state_as_record);
    }
}
pub(crate) fn resolve_sites<R: ImportResolverFacade>(
    facts: &mut HashMap<PathBuf, FileFacts>,
    queue_defs: &HashMap<PathBuf, HashMap<String, String>>,
    definitions: &HashMap<String, PathBuf>,
    resolver: &R,
    remapper: &dyn crate::PathRemapper,
) {
    if !facts
        .values()
        .any(|file| file.job_state_as_record.is_some() && !file.job_state_sites.is_empty())
    {
        return;
    }
    let mut resolved_queues = Vec::new();
    let mut unresolved = Vec::new();
    for (path, file) in facts.iter() {
        if file.job_state_as_record.is_none() || file.job_state_sites.is_empty() {
            continue;
        }
        let local = local_queues(path, file, queue_defs, definitions, resolver, remapper);
        for (index, site) in file.job_state_sites.iter().enumerate() {
            let Some(queue) = resolved_binding(
                &local,
                facts,
                resolver,
                remapper,
                path,
                &site.binding,
                definitions,
            ) else {
                let evidence = may_be_queue(facts, resolver, remapper, path, &site.binding);
                unresolved.push((path.clone(), index, evidence));
                continue;
            };
            if let Some(action) = &site.action_binding {
                if resolved_binding(&local, facts, resolver, remapper, path, action, definitions)
                    .is_none()
                {
                    continue;
                }
            }
            resolved_queues.push((path.clone(), index, queue));
        }
    }
    for (path, index, queue) in resolved_queues {
        let site = &mut facts
            .get_mut(&path)
            .expect("resolved path came from facts")
            .job_state_sites[index];
        site.queue_file = Some(queue.queue_file);
        site.queue_name = Some(queue.queue_name);
    }
    for (path, index, evidence) in unresolved {
        let site = &mut facts
            .get_mut(&path)
            .expect("unresolved path came from facts")
            .job_state_sites[index];
        site.unresolved_receiver = true;
        site.queue_evidence = evidence;
    }
}
pub(super) fn findings_and_diagnostics(
    root: &Path,
    facts: &HashMap<PathBuf, FileFacts>,
    test_scope: &dyn crate::TestScopeMatcher,
) -> (Vec<CheckFinding>, Vec<Diagnostic>) {
    let policy = facts.values().find_map(|file| {
        file.job_state_as_record
            .as_ref()
            .filter(|_| !file.job_state_sites.is_empty())
    });
    let Some(policy) = policy else {
        return (Vec::new(), Vec::new());
    };
    let allow = policy.allow_globset();
    let mut out = Vec::new();
    let mut diags = Vec::new();
    let mut receiver_notes = std::collections::BTreeMap::new();
    for (path, file) in facts {
        if test_scope.is_match(root, path)
            || !crate::file_scope::policy_in_scope(
                root,
                path,
                crate::QueueSide::Enqueues,
                test_scope,
            )
            || file.job_state_as_record.is_none()
            || file.job_state_sites.is_empty()
        {
            continue;
        }
        let allowance =
            crate::boundary::Allowance::new(root, path, allow.as_ref(), test_scope, |audit| {
                &audit.state
            });
        for site in &file.job_state_sites {
            let Some(queue_name) = &site.queue_name else {
                if site.unresolved_receiver && !allowance.abstains() {
                    if site.queue_evidence {
                        receiver_notes
                            .entry((path, &site.binding))
                            .and_modify(|line: &mut usize| *line = (*line).min(site.line))
                            .or_insert(site.line);
                    } else {
                        let kind = DiagnosticKind::AnalysisNote;
                        diags.push(receiver_note(relative_string(root, path), site.line, kind));
                    }
                }
                continue;
            };
            if site.uncertain_item {
                if allowance.abstains() {
                    continue;
                }
                diags.push(Diagnostic {
                    kind: DiagnosticKind::PolicyAbstention,
                    severity: Severity::Warning,
                    file: relative_string(root, path),
                    line: site.line,
                    message: "job-state-as-record was not judged because the enqueue argument's listing item dependency is not statically known".to_string(),
                });
                continue;
            }
            if allowance.suppresses() {
                continue;
            }
            out.push(CheckFinding {
                kind: "job-state-as-record".to_string(),
                file: relative_string(root, path),
                line: site.line,
                queue_file: site
                    .queue_file
                    .as_ref()
                    .map(|queue| relative_string(root, queue)),
                queue_name: Some(queue_name.clone()),
                job: None,
                message: message(site.pattern).to_string(),
                severity: Some(CheckSeverity::Advisory),
            });
        }
    }
    for ((path, _), line) in receiver_notes {
        let kind = DiagnosticKind::PolicyNote;
        diags.push(receiver_note(relative_string(root, path), line, kind));
    }
    (out, diags)
}
fn receiver_note(file: String, line: usize, kind: DiagnosticKind) -> Diagnostic {
    Diagnostic {
        severity: Severity::Warning,
        file,
        line,
        message: UNRESOLVED_RECEIVER_MESSAGE.to_string(),
        kind,
    }
}
fn message(pattern: JobStatePattern) -> &'static str {
    match pattern {
        JobStatePattern::GetJobStateGuard => {
            "queue job state from getJob() guards retry/remove/add; read durable work state from the database instead"
        }
        JobStatePattern::ListingFeedsAction => {
            "failed or completed queue listing feeds add/addBulk/retry; select pending work from the database instead"
        }
    }
}
