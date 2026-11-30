mod cd;
mod paths;
mod scan;
mod syntax;
mod visit;
pub(super) use paths::resolve_rel_path;
use scan::scan_nested;
pub(super) use syntax::scan_run;
use syntax::shell_base;
const MAX_NESTED_DEPTH: usize = 4;
#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) enum WorkingDir {
    Known(String),
    OutsideRepo,
    Dynamic(String),
}

#[derive(Debug)]
pub(super) struct ScriptHit {
    pub(super) line: usize,
    pub(super) kind: ScriptHitKind,
}

#[derive(Debug)]
pub(super) enum ScriptHitKind {
    Invocation { path: String, token: String },
    Unanalyzable { token: String, detail: String },
}

impl ScriptHit {
    pub(super) fn token(&self) -> Option<&str> {
        match &self.kind {
            ScriptHitKind::Invocation { token, .. } => Some(token.as_str()),
            ScriptHitKind::Unanalyzable { token, .. } => (!token.is_empty()).then_some(token),
        }
    }
}

struct ScanState<'a> {
    script_dirs: &'a [String],
    line_offset: usize,
    depth: usize,
    last_pipe_in_parent: bool,
    bash: bool,
}

pub(super) fn scan_script_in_shell(
    script: &str,
    initial_dir: WorkingDir,
    script_dirs: &[String],
    shell: Option<&str>,
) -> Vec<ScriptHit> {
    if shell.is_some_and(|shell| {
        shell_base(shell) == "bash"
            && syntax::enables_monitor(syntax::shell_invocation_options(shell))
    }) {
        return vec![syntax::uncertain_pipeline(
            1,
            "invokes Bash with job control",
        )];
    }
    let mut hits = Vec::new();
    let state = ScanState {
        script_dirs,
        line_offset: 0,
        depth: 0,
        bash: shell.is_none_or(|shell| shell_base(shell) == "bash"),
        last_pipe_in_parent: shell.is_some_and(|shell| {
            super::shell_cmd::last_pipe_in_parent(
                shell_base(shell),
                syntax::shell_invocation_options(shell),
            )
        }),
    };
    scan_nested(script, initial_dir, &state, &mut hits);
    hits.sort_by_key(|hit| hit.line);
    hits
}
