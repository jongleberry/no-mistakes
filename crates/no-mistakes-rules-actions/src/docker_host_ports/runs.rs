use super::publish::scan;
use super::workspace::{workspace_hits, WorkspaceHitKind};
use super::RULE_ID;
use crate::runner_policy::matrix::commands::{command_scripts, Variant};
use crate::script_expressions::{step_run_lines, StepRun};
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde_yaml::Value;

struct Body {
    job: String,
    step: usize,
    script: String,
    composite: bool,
    target: String,
    variant: Variant,
    custom_working_dir: bool,
}

pub fn check_parsed(rel: &str, source: &str, value: &Value, action: bool) -> Vec<RuleFinding> {
    check_parsed_with_workspace(rel, source, value, action, false).0
}

pub fn check_parsed_with_workspace(
    rel: &str,
    source: &str,
    value: &Value,
    action: bool,
    workspace_user: bool,
) -> (Vec<RuleFinding>, Vec<RuleFinding>) {
    let located = step_run_lines(source, action);
    let mut findings = Vec::new();
    let mut undecidable = Vec::new();
    if !action {
        if let Some(jobs) = value.get("jobs").and_then(Value::as_mapping) {
            findings.extend(super::ports::service_findings(rel, source, jobs));
        }
    }
    let mut seen = std::collections::BTreeSet::new();
    for body in bodies(action, value) {
        let lines = located
            .iter()
            .find(|item| item.job == body.job && item.step == body.step);
        let expanded = body.variant.remap(lines, &body.script);
        let lines = expanded.as_ref().or(lines);
        let (mut definite, mut unknown) = judge(workspace_user, rel, &body, lines);
        if workspace_user {
            let (hits, unread) = judge_workspace(rel, &body, lines);
            definite.extend(hits);
            unknown.extend(unread);
        }
        if body.variant.multiple {
            definite.retain(|hit| seen.insert((false, hit.clone())));
            unknown.retain(|hit| seen.insert((true, hit.clone())));
        }
        findings.extend(definite);
        undecidable.extend(unknown);
    }
    (findings, undecidable)
}

fn bodies(action: bool, value: &Value) -> impl Iterator<Item = Body> + '_ {
    command_scripts(action, value).map(|(script, variant)| Body {
        variant,
        target: if script.composite {
            "composite".to_string()
        } else {
            script.job.clone()
        },
        job: script.job,
        step: script.step,
        script: script.script,
        composite: script.composite,
        custom_working_dir: script.custom_working_dir,
    })
}

fn place(body: &Body, line: usize) -> String {
    if body.composite {
        format!("composite step {}", body.step)
    } else {
        let label = body.variant.label(line);
        format!("job `{}` step {}{label}", body.target, body.step)
    }
}

fn judge(
    workspace_user: bool,
    rel: &str,
    body: &Body,
    located: Option<&StepRun>,
) -> (Vec<RuleFinding>, Vec<RuleFinding>) {
    let (hits, unread) = scan(&body.script, workspace_user);
    let findings = hits
        .into_iter()
        .map(|hit| {
            let place = place(body, hit.line);
            let line = source_line(located, &body.script, hit.line, &hit.spec);
            RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: rel.to_string(),
                line,
                message: pin_message(rel, line, &place, &hit.host, &hit.spec),
                import: None,
                target: Some(body.target.clone()),
            }
        })
        .collect();
    let undecidable = unread
        .into_iter()
        .map(|hit| {
            let place = place(body, hit.line);
            let line = source_line(located, &body.script, hit.line, &hit.token);
            RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: rel.to_string(),
                line,
                message: format!("{rel}:{line}: {place} {}", hit.detail),
                import: None,
                target: Some(body.target.clone()),
            }
        })
        .collect();
    (findings, undecidable)
}

fn judge_workspace(
    rel: &str,
    body: &Body,
    located: Option<&StepRun>,
) -> (Vec<RuleFinding>, Vec<RuleFinding>) {
    let mut findings = Vec::new();
    let mut undecidable = Vec::new();
    for hit in workspace_hits(&body.script, body.custom_working_dir) {
        let place = place(body, hit.line);
        let (token, message, unknown) = match hit.kind {
            WorkspaceHitKind::MissingUser { spec: source, .. } => {
                let line = source_line(located, &body.script, hit.line, &source);
                (
                    source.clone(),
                    format!(
                        "{rel}:{line}: {place} bind-mounts the workspace with `{source}` without a literal non-root Docker user. Add `--user` or `-u` with a literal non-root user so container writes do not create root-owned workspace files."
                    ),
                    false,
                )
            }
            WorkspaceHitKind::Unanalyzable { token, detail } => {
                let line = source_line(located, &body.script, hit.line, &token);
                (token, format!("{rel}:{line}: {place} {detail}"), true)
            }
        };
        let line = source_line(located, &body.script, hit.line, &token);
        let finding = RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: RULE_ID.to_string(),
            file: rel.to_string(),
            line,
            message,
            import: None,
            target: Some(body.target.clone()),
        };
        if unknown {
            undecidable.push(finding);
        } else {
            findings.push(finding);
        }
    }
    (findings, undecidable)
}

pub(super) fn pin_message(rel: &str, line: usize, place: &str, host: &str, spec: &str) -> String {
    format!(
        "{rel}:{line}: {place} pins host port `{host}` in `{spec}`. \
         Hosted and shared runners collide when a publish mapping \
         fixes the host port. Publish a Docker-allocated port \
         (`127.0.0.1::5432`, `::5432`, `0:5432`, or the container port only). \
         A variable host port is not judged."
    )
}

fn source_line(located: Option<&StepRun>, script: &str, script_line: usize, spec: &str) -> usize {
    let Some(located) = located.filter(|item| !item.lines.is_empty()) else {
        return 1;
    };
    if script.lines().count() == located.lines.len() {
        let index = script_line.saturating_sub(1);
        return located.lines.get(index).map(|(line, _)| *line).unwrap_or(1);
    }
    located
        .lines
        .iter()
        .find(|(_, text)| text.contains(spec))
        .map(|(line, _)| *line)
        .unwrap_or(located.lines[0].0)
}
