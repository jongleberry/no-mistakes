//! GitHub Actions workflow and composite action walker for `gh api` checks.

use super::shell::{check_script, ScanEnv};
use super::workflow_helpers::{
    mapping_get, report_unparsed_shell, report_unrecognized_runner, resolve_shell, run_defaults,
    scalar_name, EffectiveShell, RunDefaults,
};
use super::{find_gh_api_line, unanalyzable_finding, ShellMessageConfig};
use crate::docker_build_secrets::action_step::composite_steps;
use crate::script_expressions::{step_run_lines, StepRun};
use crate::yaml_document::Document;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use serde_yaml::{Mapping, Value};

pub(super) struct WorkflowScan<'a> {
    pub(super) rel: &'a str,
    pub(super) document: &'a Document,
    pub(super) located: &'a [StepRun],
    pub(super) policy: Unanalyzable,
    pub(super) messages: ShellMessageConfig<'a>,
    pub(super) diagnostics: AnalysisDiagnostics,
}

pub(super) fn check_workflow_yaml(
    rel: &str,
    source: &str,
    action: bool,
    policy: Unanalyzable,
    messages: ShellMessageConfig<'_>,
) -> AnalysisDiagnostics {
    let trimmed = source.trim_start_matches('\u{feff}');
    let value: Value = match serde_yaml::from_str(trimmed) {
        Ok(value) => value,
        Err(error) => {
            let mut diagnostics = AnalysisDiagnostics::default();
            if find_gh_api_line(trimmed).is_some() {
                let line = error.location().map_or(1, |loc| loc.line());
                let detail = format!("invalid YAML ({error})");
                diagnostics.unanalyzable(
                    policy,
                    unanalyzable_finding(rel, line, &detail, messages.rule_message),
                );
            }
            return diagnostics;
        }
    };
    let Some(root) = value.as_mapping() else {
        return AnalysisDiagnostics::default();
    };
    let document = Document::parse_with_scalars(trimmed).unwrap_or_else(Document::empty);
    let located = step_run_lines(trimmed, action);
    let root_id = document.roots().first().copied();
    let mut scan = WorkflowScan {
        rel,
        document: &document,
        located: &located,
        policy,
        messages,
        diagnostics: AnalysisDiagnostics::default(),
    };
    if action {
        if let Some((steps, steps_seq)) = composite_steps(root, scan.document, root_id) {
            check_steps(
                &mut scan,
                "",
                steps,
                steps_seq,
                &RunDefaults { shell: None },
                None,
                true,
            );
        }
    } else {
        check_jobs(&mut scan, root, root_id);
    }
    scan.diagnostics
}

fn check_jobs(scan: &mut WorkflowScan<'_>, root: &Mapping, root_id: Option<usize>) {
    let Some(jobs) = mapping_get(root, "jobs").and_then(Value::as_mapping) else {
        return;
    };
    let wf_defaults = run_defaults(root);
    let jobs_node = root_id.and_then(|id| scan.document.field(id, "jobs"));
    for (job_key, job_val) in jobs {
        let Some(job) = job_val.as_mapping() else {
            continue;
        };
        let Some(steps) = mapping_get(job, "steps").and_then(Value::as_sequence) else {
            continue;
        };
        let job_id = scalar_name(job_key);
        let job_defaults = run_defaults(job);
        let defaults = RunDefaults {
            shell: job_defaults.shell.or(wf_defaults.shell),
        };
        let steps_seq = jobs_node
            .and_then(|id| scan.document.field(id, &job_id))
            .and_then(|id| scan.document.field(id, "steps"))
            .and_then(|id| scan.document.sequence(id));
        check_steps(scan, &job_id, steps, steps_seq, &defaults, Some(job), false);
    }
}

fn check_steps(
    scan: &mut WorkflowScan<'_>,
    job_id: &str,
    steps: &[Value],
    steps_seq: Option<&[usize]>,
    defaults: &RunDefaults<'_>,
    job: Option<&Mapping>,
    composite: bool,
) {
    for (idx, step_val) in steps.iter().enumerate() {
        let Some(step) = step_val.as_mapping() else {
            continue;
        };
        let Some(run_val) = mapping_get(step, "run") else {
            continue;
        };
        let step_id = steps_seq.and_then(|items| items.get(idx)).copied();
        let run_line = step_id
            .and_then(|id| scan.document.field(id, "run"))
            .map_or(1, |id| scan.document.resolved(id).line);
        let Some(script) = run_val.as_str() else {
            let f = unanalyzable_finding(
                scan.rel,
                run_line,
                "step `run` value is not a string",
                scan.messages.rule_message,
            );
            scan.diagnostics.unanalyzable(scan.policy, f);
            continue;
        };
        let step_num = idx + 1;
        let place = if composite {
            format!("composite step {step_num}")
        } else {
            format!("job `{job_id}` step {step_num}")
        };
        let base_line = scan
            .located
            .iter()
            .find(|item| item.job == job_id && item.step == step_num)
            .and_then(|item| item.lines.first().map(|(line, _)| *line))
            .unwrap_or(run_line);
        let shell = mapping_get(step, "shell")
            .and_then(Value::as_str)
            .or(defaults.shell);
        match resolve_shell(shell, job, composite) {
            EffectiveShell::Posix => {
                let env = ScanEnv {
                    rel: scan.rel,
                    base_line,
                    place: Some(&place),
                    policy: scan.policy,
                    messages: scan.messages,
                };
                check_script(&env, script, &mut scan.diagnostics);
            }
            EffectiveShell::NonPosix(name) => report_unparsed_shell(scan, script, base_line, name),
            EffectiveShell::Unknown(name) => report_unparsed_shell(scan, script, base_line, &name),
            EffectiveShell::UnrecognizedRunner => {
                report_unrecognized_runner(scan, script, base_line);
            }
        }
    }
}
