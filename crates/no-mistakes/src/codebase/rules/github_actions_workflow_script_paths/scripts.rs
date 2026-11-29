mod cd;
mod paths;
mod syntax;
mod visit;
use crate::codebase::rules::github_actions_download_integrity::words;
use cd::DirectoryHistory;
pub(super) use paths::resolve_rel_path;
use paths::{is_dynamic_word, unanalyzable};
use syntax::{control_depth, known_shell, pipeline_groups, shell_base, syntax_abstention};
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
}

pub(super) fn scan_run(
    script: &str,
    shell: Option<&str>,
    initial_dir: WorkingDir,
    script_dirs: &[String],
) -> Vec<ScriptHit> {
    if let Some(name) = shell.map(shell_base).filter(|name| !known_shell(name)) {
        return vec![unanalyzable(
            1,
            name.to_string(),
            format!(
                "runs with shell `{name}`, which this check cannot parse, so repository scripts in the step were not checked against workflow path filters. Use a shell this check parses."
            ),
        )];
    }
    scan_script_in_shell(script, initial_dir, script_dirs, shell)
}

#[cfg(test)]
pub(super) fn scan_script(
    script: &str,
    initial_dir: WorkingDir,
    script_dirs: &[String],
) -> Vec<ScriptHit> {
    scan_script_in_shell(script, initial_dir, script_dirs, None)
}

fn scan_script_in_shell(
    script: &str,
    initial_dir: WorkingDir,
    script_dirs: &[String],
    shell: Option<&str>,
) -> Vec<ScriptHit> {
    let mut hits = Vec::new();
    let state = ScanState {
        script_dirs,
        line_offset: 0,
        depth: 0,
        last_pipe_in_parent: shell.is_some_and(|shell| {
            super::shell_cmd::last_pipe_in_parent(
                shell_base(shell),
                shell.split_whitespace().skip(1),
            )
        }),
    };
    scan_nested(script, initial_dir, &state, &mut hits);
    hits.sort_by_key(|hit| hit.line);
    hits
}

fn scan_nested(
    script: &str,
    mut dir: WorkingDir,
    state: &ScanState<'_>,
    hits: &mut Vec<ScriptHit>,
) {
    let parsed = words::parse(script);
    if let Some(reason) = syntax_abstention(&parsed) {
        hits.push(unanalyzable(
            1 + state.line_offset,
            String::new(),
            format!("contains {reason}, so invoked repository scripts could not be checked against workflow path filters. Fix the shell syntax in this step."),
        ));
        return;
    }
    let groups = pipeline_groups(&parsed.commands, state.last_pipe_in_parent);
    let mut group_dirs = Vec::new();
    let mut history = DirectoryHistory::default();
    let mut dir_timeline = vec![(0usize, dir.clone())];
    let mut depth = 0i32;
    let mut conditional_cd = false;
    for (index, command) in parsed.commands.iter().enumerate() {
        if let Some(end) = groups[index] {
            group_dirs.push((end, dir.clone(), history.clone(), depth, conditional_cd));
        }
        if let Some((_, parent_dir, parent_history, parent_depth, parent_conditional)) =
            group_dirs.pop_if(|group| group.0 == index)
        {
            dir = parent_dir;
            history = parent_history;
            depth = parent_depth;
            conditional_cd = parent_conditional;
            dir_timeline.push((command.anchor, dir.clone()));
        }
        let (opens, closes) = control_depth(&command.words);
        depth += opens as i32;
        let Some((name, at)) = words::command_at(&command.words) else {
            depth = (depth - closes as i32).max(0);
            continue;
        };
        let cmd_word = &command.words[at];
        let cmd_line = cmd_word.line + state.line_offset;
        if matches!(name.as_str(), "cd" | "pushd" | "popd") {
            if command.pipeline
                && groups[index].is_none()
                && (command.pipes_to_next || !state.last_pipe_in_parent)
            {
                depth = (depth - closes as i32).max(0);
                continue;
            }
            conditional_cd = depth > 0;
            dir = history.change(&name, &dir, command, at, conditional_cd);
            if let Some(next) = parsed.commands.get(index + 1) {
                dir_timeline.push((next.anchor, dir.clone()));
            }
            depth = (depth - closes as i32).max(0);
            continue;
        }
        if closes > 0 && conditional_cd {
            dir = WorkingDir::Dynamic("conditional cd".to_string());
            dir_timeline.push((command.anchor, dir.clone()));
        }
        depth = (depth - closes as i32).max(0);
        if is_dynamic_word(cmd_word, command.dynamic) {
            hits.push(unanalyzable(
                cmd_line,
                cmd_word.text.clone(),
                format!("invokes dynamic command `{}`, which cannot be statically checked against workflow path filters. Call the script or command with a literal path.", cmd_word.text),
            ));
            continue;
        }
        if name == "eval" {
            hits.push(unanalyzable(
                cmd_line,
                "eval".to_string(),
                "invokes `eval`, which cannot be statically checked against workflow path filters. Replace `eval` with a direct script invocation.".to_string(),
            ));
            continue;
        }
        if visit::try_shell_c(&name, command, at, &dir, state, hits) {
            continue;
        }
        visit::inspect_command(&name, command, at, &dir, state, hits);
    }
    visit::scan_substitutions(&parsed.substitutions, &dir_timeline, state, hits);
}
