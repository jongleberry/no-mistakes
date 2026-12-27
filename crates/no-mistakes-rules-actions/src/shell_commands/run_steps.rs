//! The `run` scripts of a workflow or composite action that a POSIX shell runs.

use crate::yaml_document::Document;
use crate::yaml_traversal::AliasTraversal;
use std::ops::Range;

mod sequence;
mod shell;

use sequence::{collect, DefaultShell};
use shell::{default_shell, key_name, names_windows, posix_template};

pub struct RunStep {
    /// The script with each `${{ ... }}` masked, so offsets match the source.
    pub script: String,
    /// The script as written.
    pub text: String,
    /// The bytes of the YAML scalar that holds the script.
    pub span: Range<usize>,
    pub(crate) line: usize,
    /// The line of a whole-step alias use, when this occurrence comes from one.
    pub(crate) alias_line: Option<usize>,
    /// The job key, or empty for a composite action.
    pub job: String,
    /// The index of the foreground step in its job.
    pub step: usize,
    pub(crate) root: usize,
    pub(crate) job_node: Option<usize>,
    pub(crate) step_node: usize,
    /// The outermost step whose `parallel` group runs this one, when nested in one.
    pub(crate) parallel_group: Option<usize>,
    /// Every enclosing `parallel` group is unconditional.
    pub(crate) parallel_definitely_runs: bool,
    /// Whether the step shell is known to stop when a command fails.
    pub(crate) errexit: bool,
    /// Whether a pipeline returns a failing stage's status.
    pub(crate) pipefail: bool,
    /// Whether the step shell reads commands without executing them.
    pub(crate) noexec: bool,
}

struct Scope {
    job: String,
    job_node: Option<usize>,
    root: usize,
}

pub(crate) struct RunStepOccurrences {
    pub(crate) steps: Vec<RunStep>,
    pub(crate) limited: bool,
}

/// Every `jobs.*.steps[*].run` and `runs.steps[*].run`, leaving out steps for
/// `pwsh`, `cmd`, `python`, an unknown shell template or a Windows runner.
pub fn run_steps(source: &str) -> Vec<RunStep> {
    let Some(document) = Document::parse_with_scalars(source) else {
        return Vec::new();
    };
    let mut steps = run_step_occurrences(&document, source, 0).steps;
    steps.sort_by_key(|step| step.span.start);
    // An aliased step or script is one piece of source.
    steps.dedup_by_key(|step| step.span.start);
    steps
}

pub(crate) fn run_step_occurrences(
    document: &Document,
    source: &str,
    start_root: usize,
) -> RunStepOccurrences {
    let mut occurrences = RunStepOccurrences {
        steps: Vec::new(),
        limited: false,
    };
    let mut traversal = AliasTraversal::new(document);
    for &root in document.roots().iter().skip(start_root) {
        if let Some(runs) = document.field(root, "runs") {
            collect(
                document,
                source,
                runs,
                DefaultShell {
                    shell: None,
                    posix: None,
                },
                &Scope {
                    job: String::new(),
                    job_node: None,
                    root,
                },
                &mut occurrences.steps,
                &mut traversal,
            );
        }
        let workflow_shell = default_shell(document, root);
        let jobs = document
            .field(root, "jobs")
            .and_then(|id| document.mapping(id))
            .unwrap_or_default();
        for &[key, job] in jobs.as_chunks::<2>().0 {
            let default = default_shell(document, job).or(workflow_shell);
            let shell = default.map(posix_template);
            let windows = document.field(job, "container").is_none()
                && document
                    .field(job, "runs-on")
                    .is_some_and(|id| names_windows(document, id));
            let fallback = shell.or(windows.then_some(false));
            collect(
                document,
                source,
                job,
                DefaultShell {
                    shell: default,
                    posix: fallback,
                },
                &Scope {
                    job: key_name(document, key),
                    job_node: Some(job),
                    root,
                },
                &mut occurrences.steps,
                &mut traversal,
            );
        }
    }
    occurrences.limited = traversal.limited();
    occurrences
}
