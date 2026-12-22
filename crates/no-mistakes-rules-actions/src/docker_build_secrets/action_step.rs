use super::build_push::inspect_build_push_step;
use super::findings::unresolved;
use super::invoked_scripts::{
    effective_job_defaults, is_posix_shell, mapping_get, run_defaults, scan_invoked_tokens,
    RunDefaults, ScriptScanState,
};
use super::options::CompiledOptions;
use super::shell_build::{check_script_into, ShellScanCtx};
use crate::yaml_document::Document;
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use serde_yaml::Value;

pub enum ActionScriptRef {
    Found(String),
    Unreadable(String),
    Missing,
}

pub(super) struct StepEnv<'a> {
    pub(super) rel: &'a str,
    pub(super) target: &'a str,
    pub(super) document: &'a Document,
    pub(super) policy: Unanalyzable,
    pub(super) options: &'a CompiledOptions,
}

struct YamlScan<'a> {
    rel: &'a str,
    document: &'a Document,
    policy: Unanalyzable,
    options: &'a CompiledOptions,
    load_script: &'a dyn Fn(&str) -> ActionScriptRef,
    script_state: ScriptScanState,
    diagnostics: AnalysisDiagnostics,
}

pub fn check_workflow_yaml(
    rel: &str,
    source: &str,
    action: bool,
    policy: Unanalyzable,
    options: &CompiledOptions,
    load_script: &dyn Fn(&str) -> ActionScriptRef,
) -> AnalysisDiagnostics {
    if options.is_inactive() {
        return AnalysisDiagnostics::default();
    }
    let value: Value = match serde_yaml::from_str(source) {
        Ok(value) => value,
        Err(error) => {
            let mut diagnostics = AnalysisDiagnostics::default();
            diagnostics.unanalyzable(
                policy,
                unresolved(
                    rel,
                    error.location().map_or(1, |loc| loc.line()),
                    "unanalyzable",
                    &format!("invalid YAML ({error})"),
                ),
            );
            return diagnostics;
        }
    };
    let document = Document::parse_with_scalars(source).unwrap_or_else(Document::empty);
    let root_id = document.roots().first().copied();
    let Some(root) = value.as_mapping() else {
        return AnalysisDiagnostics::default();
    };
    let mut state = YamlScan {
        rel,
        document: &document,
        policy,
        options,
        load_script,
        script_state: ScriptScanState::default(),
        diagnostics: AnalysisDiagnostics::default(),
    };
    if action {
        check_composite_steps(&mut state, root, root_id);
    } else {
        check_jobs(&mut state, root, root_id);
    }
    state.diagnostics
}

pub(crate) fn composite_steps<'a>(
    root: &'a serde_yaml::Mapping,
    document: &'a Document,
    root_id: Option<usize>,
) -> Option<(&'a [Value], Option<&'a [usize]>)> {
    let runs = mapping_get(root, "runs").and_then(Value::as_mapping)?;
    if !mapping_get(runs, "using")
        .and_then(Value::as_str)
        .is_some_and(|u| u.eq_ignore_ascii_case("composite"))
    {
        return None;
    }
    let steps = mapping_get(runs, "steps").and_then(Value::as_sequence)?;
    let steps_seq = root_id
        .and_then(|id| document.field(id, "runs"))
        .and_then(|id| document.field(id, "steps"))
        .and_then(|id| document.sequence(id));
    Some((steps, steps_seq))
}

fn check_composite_steps(
    state: &mut YamlScan<'_>,
    root: &serde_yaml::Mapping,
    root_id: Option<usize>,
) {
    let Some((steps, steps_seq)) = composite_steps(root, state.document, root_id) else {
        return;
    };
    let defaults = RunDefaults {
        shell: None,
        workdir: None,
    };
    check_steps(state, "composite", steps, steps_seq, &defaults);
}

fn check_jobs(state: &mut YamlScan<'_>, root: &serde_yaml::Mapping, root_id: Option<usize>) {
    let Some(jobs) = mapping_get(root, "jobs").and_then(Value::as_mapping) else {
        return;
    };
    let wf_defaults = run_defaults(root);
    let jobs_id = root_id.and_then(|id| state.document.field(id, "jobs"));
    for (job_key, job_val) in jobs {
        let (Some(workflow_job_id), Some(job)) = (job_key.as_str(), job_val.as_mapping()) else {
            continue;
        };
        let Some(steps) = mapping_get(job, "steps").and_then(Value::as_sequence) else {
            continue;
        };
        let defaults = effective_job_defaults(&wf_defaults, job);
        let steps_seq = jobs_id
            .and_then(|id| state.document.field(id, workflow_job_id))
            .and_then(|id| state.document.field(id, "steps"))
            .and_then(|id| state.document.sequence(id));
        check_steps(state, workflow_job_id, steps, steps_seq, &defaults);
    }
}

fn check_steps(
    state: &mut YamlScan<'_>,
    target: &str,
    steps: &[Value],
    steps_seq: Option<&[usize]>,
    defaults: &RunDefaults<'_>,
) {
    let env = StepEnv {
        rel: state.rel,
        target,
        document: state.document,
        policy: state.policy,
        options: state.options,
    };
    for (idx, step_val) in steps.iter().enumerate() {
        let Some(step) = step_val.as_mapping() else {
            continue;
        };
        let step_id = steps_seq.and_then(|items| items.get(idx)).copied();
        if let Some(uses) = mapping_get(step, "uses").and_then(Value::as_str) {
            if env.options.matches_build_push_action(uses) {
                inspect_build_push_step(&env, uses, step, step_id, &mut state.diagnostics);
            }
        }
        let Some(script) = mapping_get(step, "run").and_then(Value::as_str) else {
            continue;
        };
        let shell = mapping_get(step, "shell")
            .and_then(Value::as_str)
            .or(defaults.shell);
        if is_posix_shell(shell) {
            let run_id = step_id.and_then(|id| state.document.field(id, "run"));
            let base_line = run_id.map_or(1, |id| state.document.resolved(id).line);
            let ctx = ShellScanCtx {
                rel: state.rel,
                base_line,
                fixed_target: Some(target),
                script_origin: None,
                policy: state.policy,
                options: state.options,
            };
            let invoked = check_script_into(&ctx, script, &mut state.diagnostics);
            let workdir = mapping_get(step, "working-directory")
                .and_then(Value::as_str)
                .or(defaults.workdir);
            scan_invoked_tokens(
                &invoked,
                workdir,
                state.policy,
                state.options,
                state.load_script,
                &mut state.script_state,
                &mut state.diagnostics,
            );
        }
    }
}
