use super::cd::{is_directory_command, DirectoryHistory};
use super::paths::unanalyzable;
use super::pipeline::{PipelineSettings, PipelineUncertainty};
use super::syntax::{self, control_depth, pipeline_groups, syntax_abstention};
use super::{visit, ScanState, ScriptHit, WorkingDir};
use crate::codebase::rules::github_actions_download_integrity::words;

pub(super) fn scan_nested(
    script: &str,
    mut dir: WorkingDir,
    state: &ScanState<'_>,
    hits: &mut Vec<ScriptHit>,
) {
    let mut bash_scope = if state.bash {
        syntax::BashScope::inspect(script, state.line_offset)
    } else {
        syntax::BashScope::default()
    };
    let source = syntax::mask_subshell_delimiters(script, &bash_scope.subshells);
    let parsed = words::parse_with_quoted_variadics(&source);
    if let Some(reason) = syntax_abstention(&parsed) {
        hits.push(unanalyzable(
            1 + state.line_offset,
            String::new(),
            format!("contains {reason}, so invoked repository scripts could not be checked against workflow path filters. Fix the shell syntax in this step."),
        ));
        return;
    }
    let groups = pipeline_groups(&parsed.commands, &bash_scope.subshells);
    let mut pipeline = state.pipeline;
    let mut group_dirs: Vec<(
        usize,
        WorkingDir,
        DirectoryHistory,
        i32,
        bool,
        PipelineSettings,
        bool,
    )> = Vec::new();
    let mut history = DirectoryHistory::default();
    let mut timeline = vec![(0usize, dir.clone(), pipeline)];
    let mut depth = 0i32;
    let mut conditional_cd = false;
    for (index, command) in parsed.commands.iter().enumerate() {
        let next_anchor = parsed
            .commands
            .get(index + 1)
            .map_or(usize::MAX, |next| next.anchor);
        while let Some((
            _,
            parent_dir,
            parent_history,
            parent_depth,
            parent_conditional,
            parent_pipeline,
            may_run_in_parent,
        )) = group_dirs.pop_if(|group| group.0 == index)
        {
            if may_run_in_parent {
                if dir != parent_dir {
                    dir = WorkingDir::Dynamic("Bash pipeline directory".to_string());
                }
                if history != parent_history {
                    history = DirectoryHistory::default();
                }
                pipeline = pipeline.join(parent_pipeline);
            } else {
                dir = parent_dir;
                history = parent_history;
                pipeline = parent_pipeline;
            }
            depth = parent_depth;
            conditional_cd = parent_conditional;
            timeline.push((command.anchor, dir.clone(), pipeline));
        }
        for &(end, final_stage) in &groups[index] {
            let parent = pipeline.parent();
            if end > index && (!final_stage || parent != Some(true)) {
                group_dirs.push((
                    end,
                    dir.clone(),
                    history.clone(),
                    depth,
                    conditional_cd,
                    pipeline,
                    final_stage && parent.is_none(),
                ));
            }
        }
        let parent = pipeline.parent();
        let plain_pipeline_stage = command.pipeline && groups[index].is_empty();
        let can_change_parent =
            !command.pipes_to_next && (!plain_pipeline_stage || parent != Some(false));
        let recorded_option = record_bash_uncertainties(
            &mut bash_scope,
            next_anchor,
            can_change_parent,
            &dir,
            &mut pipeline,
            &mut timeline,
            hits,
        );
        let (opens, closes) = control_depth(&command.words);
        depth += opens as i32;
        let Some((name, at)) = words::command_at(&command.words) else {
            depth = (depth - closes as i32).max(0);
            continue;
        };
        if state.bash && !recorded_option {
            let setting = syntax::pipeline_setting(
                &name,
                command,
                at,
                command.words[at].line + state.line_offset,
                !bash_scope.is_plain(command.anchor, next_anchor),
            );
            if apply_pipeline_setting(setting, can_change_parent, &mut pipeline, hits) {
                timeline.push((next_anchor, dir.clone(), pipeline));
            }
        }
        if is_directory_command(&name, &command.words[at + 1..], command.dynamic) {
            if !can_change_parent {
                depth = (depth - closes as i32).max(0);
                continue;
            }
            let is_conditional = depth > 0
                || (plain_pipeline_stage && parent.is_none())
                || (name == "pushd" && bash_scope.guards_pushd(command.anchor, next_anchor));
            if name != "dirs" {
                conditional_cd = is_conditional;
            }
            dir = history.change(&name, &dir, command, at, is_conditional);
            if let Some(next) = parsed.commands.get(index + 1) {
                timeline.push((next.anchor, dir.clone(), pipeline));
            }
            depth = (depth - closes as i32).max(0);
            continue;
        }
        if closes > 0 && conditional_cd {
            dir = WorkingDir::Dynamic("conditional cd".to_string());
            timeline.push((command.anchor, dir.clone(), pipeline));
        }
        depth = (depth - closes as i32).max(0);
        visit::inspect_invocation(&name, command, at, &dir, state, hits);
    }
    while let Some((change, _)) = bash_scope.take_uncertainty_before(usize::MAX) {
        hits.push(change.hit);
    }
    visit::scan_substitutions(&parsed.substitutions, &timeline, state, hits);
}

fn apply_pipeline_setting(
    setting: Result<Option<bool>, PipelineUncertainty>,
    can_change_parent: bool,
    pipeline: &mut PipelineSettings,
    hits: &mut Vec<ScriptHit>,
) -> bool {
    match setting {
        Ok(Some(enabled)) if can_change_parent => {
            pipeline.set_lastpipe(enabled);
            true
        }
        Err(change) => {
            hits.push(change.hit);
            if can_change_parent {
                pipeline.uncertain(change.option);
            }
            can_change_parent
        }
        Ok(_) => false,
    }
}

fn record_bash_uncertainties(
    bash_scope: &mut syntax::BashScope,
    next_anchor: usize,
    can_change_parent: bool,
    dir: &WorkingDir,
    pipeline: &mut PipelineSettings,
    timeline: &mut Vec<(usize, WorkingDir, PipelineSettings)>,
    hits: &mut Vec<ScriptHit>,
) -> bool {
    let mut recorded = false;
    while let Some((change, applies)) = bash_scope.take_uncertainty_before(next_anchor) {
        hits.push(change.hit);
        if applies && can_change_parent {
            pipeline.uncertain(change.option);
            timeline.push((next_anchor, dir.clone(), *pipeline));
        }
        recorded = true;
    }
    recorded
}
