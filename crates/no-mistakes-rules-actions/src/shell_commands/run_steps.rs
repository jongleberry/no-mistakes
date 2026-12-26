//! The `run` scripts of a workflow or composite action that a POSIX shell runs.

use crate::docker_build_secrets::secret_expr::mask_github_expressions;
use crate::run_scripts::{is_bourne_shell, is_bourne_step};
use crate::yaml_document::{Document, Kind};
use std::ops::Range;

pub struct RunStep {
    /// The script with each `${{ ... }}` masked, so offsets match the source.
    pub script: String,
    /// The script as written.
    pub text: String,
    /// The bytes of the YAML scalar that holds the script.
    pub span: Range<usize>,
    pub(crate) line: usize,
    /// The job key, or empty for a composite action.
    pub job: String,
    /// The index of the step in its job.
    pub step: usize,
    pub(crate) root: usize,
    pub(crate) job_node: Option<usize>,
    pub(crate) step_node: usize,
}

struct Scope {
    job: String,
    job_node: Option<usize>,
    root: usize,
}

/// Every `jobs.*.steps[*].run` and `runs.steps[*].run`, leaving out steps for
/// `pwsh`, `cmd`, `python`, an unknown shell template or a Windows runner.
pub fn run_steps(source: &str) -> Vec<RunStep> {
    let Some(document) = Document::parse_with_scalars(source) else {
        return Vec::new();
    };
    let mut steps = run_step_occurrences(&document, source, 0);
    steps.sort_by_key(|step| step.span.start);
    // An aliased step or script is one piece of source.
    steps.dedup_by_key(|step| step.span.start);
    steps
}

pub(crate) fn run_step_occurrences(
    document: &Document,
    source: &str,
    start_root: usize,
) -> Vec<RunStep> {
    let mut steps = Vec::new();
    for &root in document.roots().iter().skip(start_root) {
        if let Some(runs) = document.field(root, "runs") {
            collect(
                document,
                source,
                runs,
                None,
                Scope {
                    job: String::new(),
                    job_node: None,
                    root,
                },
                &mut steps,
            );
        }
        let workflow_shell = default_shell(document, root);
        let jobs = document
            .field(root, "jobs")
            .and_then(|id| document.mapping(id))
            .unwrap_or_default();
        for &[key, job] in jobs.as_chunks::<2>().0 {
            let shell = default_shell(document, job)
                .or(workflow_shell)
                .map(posix_template);
            let windows = document.field(job, "container").is_none()
                && document
                    .field(job, "runs-on")
                    .is_some_and(|id| names_windows(document, id));
            let fallback = shell.or(windows.then_some(false));
            collect(
                document,
                source,
                job,
                fallback,
                Scope {
                    job: key_name(document, key),
                    job_node: Some(job),
                    root,
                },
                &mut steps,
            );
        }
    }
    steps
}

fn collect(
    document: &Document,
    source: &str,
    owner: usize,
    default_posix: Option<bool>,
    scope: Scope,
    out: &mut Vec<RunStep>,
) {
    let steps = document
        .field(owner, "steps")
        .and_then(|id| document.sequence(id));
    for (index, &step) in steps.unwrap_or_default().iter().enumerate() {
        let Some(run) = document.field(step, "run") else {
            continue;
        };
        let shell = document
            .field(step, "shell")
            .and_then(|id| document.scalar(id));
        let node = document.resolved(run);
        let (Kind::String(text), Some(span)) = (&node.kind, node.bytes.clone()) else {
            continue;
        };
        if !is_bourne_step(shell, default_posix.unwrap_or(true)) {
            continue;
        }
        let line = node.line;
        let Some(script) = mask_github_expressions(text) else {
            continue;
        };
        if source.get(span.clone()).is_some() {
            out.push(RunStep {
                script,
                text: text.clone(),
                span,
                line,
                job: scope.job.clone(),
                step: index,
                root: scope.root,
                job_node: scope.job_node,
                step_node: step,
            });
        }
    }
}

fn key_name(document: &Document, key: usize) -> String {
    document
        .scalar_or_primitive(key)
        .unwrap_or_default()
        .to_owned()
}

fn default_shell(document: &Document, owner: usize) -> Option<&str> {
    let run = document.field(document.field(owner, "defaults")?, "run")?;
    document.scalar(document.field(run, "shell")?)
}

fn posix_template(shell: &str) -> bool {
    is_bourne_shell(shell)
}

fn names_windows(document: &Document, id: usize) -> bool {
    if let Some(label) = document.scalar(id) {
        let label = label.to_ascii_lowercase();
        return label == "windows" || label.starts_with("windows-");
    }
    if let Some(labels) = document.field(id, "labels") {
        return names_windows(document, labels);
    }
    document
        .sequence(id)
        .is_some_and(|items| items.iter().any(|&item| names_windows(document, item)))
}
