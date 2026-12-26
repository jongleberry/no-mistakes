use crate::run_scripts::is_bourne_step;
mod argument;
mod cd;
mod moved;
mod paths;
mod pipeline;
mod scan;
mod syntax;
mod visit;
pub use paths::resolve_rel_path;
use pipeline::{PipelineSettings, UncertainOption};
use scan::scan_nested;
use syntax::shell_base;
pub use syntax::{scan_run, scan_run_all, scan_run_on};
const MAX_NESTED_DEPTH: usize = 4;
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WorkingDir {
    Known(String),
    OutsideRepo,
    Dynamic(String),
}

#[derive(Debug)]
pub struct ScriptHit {
    pub line: usize,
    pub kind: ScriptHitKind,
}

#[derive(Debug)]
pub enum ScriptHitKind {
    Invocation {
        path: String,
        token: String,
        dir: WorkingDir,
    },
    Unanalyzable {
        token: String,
        detail: String,
    },
}

impl ScriptHit {
    pub fn token(&self) -> Option<&str> {
        match &self.kind {
            ScriptHitKind::Invocation { token, .. } => Some(token.as_str()),
            ScriptHitKind::Unanalyzable { token, .. } => (!token.is_empty()).then_some(token),
        }
    }
}

type DirectoryFunctions = std::collections::BTreeMap<String, usize>;

struct ScanState<'a> {
    inherited: &'a DirectoryFunctions,
    script_dirs: &'a [String],
    line_offset: usize,
    depth: usize,
    pipeline: PipelineSettings,
    bash: bool,
    /// The step's shell is not a Bourne one, so `\` escapes no quote.
    literal_backslash: bool,
    all_scripts: bool,
}

pub(super) fn scan_script_in_shell(
    script: &str,
    initial_dir: WorkingDir,
    script_dirs: &[String],
    shell: Option<&str>,
    assume_bourne: bool,
) -> Vec<ScriptHit> {
    let literal = !is_bourne_step(shell, assume_bourne);
    scan_mode(script, initial_dir, script_dirs, shell, false, literal)
}

pub fn scan_all_scripts_in_shell(
    script: &str,
    initial_dir: WorkingDir,
    shell: Option<&str>,
    assume_bourne: bool,
) -> Vec<ScriptHit> {
    let literal = !is_bourne_step(shell, assume_bourne);
    scan_mode(script, initial_dir, &[], shell, true, literal)
}

fn scan_mode(
    script: &str,
    initial_dir: WorkingDir,
    script_dirs: &[String],
    shell: Option<&str>,
    all_scripts: bool,
    literal_backslash: bool,
) -> Vec<ScriptHit> {
    let mut hits = Vec::new();
    let shell_info =
        shell.map(|shell| (shell_base(shell), syntax::shell_invocation_options(shell)));
    let monitor = shell_info.as_ref().is_some_and(|(base, options)| {
        base == "bash" && syntax::enables_monitor(options.iter().map(String::as_str))
    });
    if monitor {
        hits.push(syntax::uncertain_pipeline(
            1,
            "invokes Bash with job control",
        ));
    }
    let mut pipeline =
        PipelineSettings::known(shell_info.as_ref().is_some_and(|(base, options)| {
            super::shell_cmd::last_pipe_in_parent(base, options.iter().map(String::as_str))
        }));
    if monitor {
        pipeline.uncertain(UncertainOption::Monitor);
    }
    let state = ScanState {
        inherited: &DirectoryFunctions::new(),
        script_dirs,
        line_offset: 0,
        depth: 0,
        bash: shell_info.as_ref().is_none_or(|(base, _)| base == "bash"),
        pipeline,
        literal_backslash,
        all_scripts,
    };
    scan_nested(script, initial_dir, &state, &mut hits);
    hits.sort_by_key(|hit| hit.line);
    hits
}

#[cfg(test)]
mod tests;
