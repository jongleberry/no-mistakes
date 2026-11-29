mod cd;
mod paths;
mod syntax;
mod visit;
use crate::codebase::rules::github_actions_download_integrity::words;
use cd::{is_directory_command, DirectoryHistory};
pub(super) use paths::resolve_rel_path;
use paths::{is_dynamic_word, unanalyzable};
pub(super) use syntax::scan_run;
use syntax::{control_depth, pipeline_groups, shell_base, syntax_abstention};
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
    let groups = pipeline_groups(&parsed.commands);
    let mut last_pipe_in_parent = state.last_pipe_in_parent;
    let mut group_dirs = Vec::new();
    let mut history = DirectoryHistory::default();
    let mut timeline = vec![(0usize, dir.clone(), last_pipe_in_parent)];
    let mut depth = 0i32;
    let mut conditional_cd = false;
    for (index, command) in parsed.commands.iter().enumerate() {
        for &(end, final_stage) in &groups[index] {
            if !final_stage || !last_pipe_in_parent {
                group_dirs.push((
                    end,
                    dir.clone(),
                    history.clone(),
                    depth,
                    conditional_cd,
                    last_pipe_in_parent,
                ));
            }
        }
        while let Some((
            _,
            parent_dir,
            parent_history,
            parent_depth,
            parent_conditional,
            parent_pipe,
        )) = group_dirs.pop_if(|group| group.0 == index)
        {
            dir = parent_dir;
            history = parent_history;
            depth = parent_depth;
            conditional_cd = parent_conditional;
            last_pipe_in_parent = parent_pipe;
            timeline.push((command.anchor, dir.clone(), last_pipe_in_parent));
        }
        let (opens, closes) = control_depth(&command.words);
        depth += opens as i32;
        let Some((name, at)) = words::command_at(&command.words) else {
            depth = (depth - closes as i32).max(0);
            continue;
        };
        let cmd_word = &command.words[at];
        let cmd_line = cmd_word.line + state.line_offset;
        if state.bash
            && !command.pipes_to_next
            && (!command.pipeline || !groups[index].is_empty() || last_pipe_in_parent)
        {
            match syntax::pipeline_setting(&name, command, at, cmd_line, depth > 0) {
                Ok(Some(enabled)) => {
                    last_pipe_in_parent = enabled;
                    if let Some(next) = parsed.commands.get(index + 1) {
                        timeline.push((next.anchor, dir.clone(), last_pipe_in_parent));
                    }
                }
                Err(hit) => {
                    hits.push(hit);
                    return;
                }
                Ok(None) => {}
            }
        }
        if is_directory_command(&name, &command.words[at + 1..]) {
            if command.pipes_to_next
                || command.pipeline && groups[index].is_empty() && !last_pipe_in_parent
            {
                depth = (depth - closes as i32).max(0);
                continue;
            }
            conditional_cd = depth > 0;
            dir = history.change(&name, &dir, command, at, conditional_cd);
            if let Some(next) = parsed.commands.get(index + 1) {
                timeline.push((next.anchor, dir.clone(), last_pipe_in_parent));
            }
            depth = (depth - closes as i32).max(0);
            continue;
        }
        if closes > 0 && conditional_cd {
            dir = WorkingDir::Dynamic("conditional cd".to_string());
            timeline.push((command.anchor, dir.clone(), last_pipe_in_parent));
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
    visit::scan_substitutions(&parsed.substitutions, &timeline, state, hits);
}
