mod context;

use self::context::ScanContext;
use super::cd::{directory_noop, is_directory_command};
use super::paths::{self, unanalyzable};
use super::pipeline::{PipelineSettings, PipelineUncertainty};
use super::syntax::{self, control_depth, pipeline_groups, syntax_abstention};
use super::{moved, visit, ScanState, ScriptHit, WorkingDir};
use crate::download_integrity::words;

pub(super) fn scan_nested(
    script: &str,
    dir: WorkingDir,
    state: &ScanState<'_>,
    hits: &mut Vec<ScriptHit>,
) {
    let mut bash_scope = if !state.literal_backslash {
        syntax::BashScope::inspect(script, state.line_offset, state.bash, state.inherited)
    } else {
        syntax::BashScope::default()
    };
    // Non-Bourne shells and rejected trees keep the permissive reader and
    // its established diagnostics for unterminated quotes and substitutions.
    let parsed = bash_scope.parsed.take().unwrap_or_else(|| {
        let source = syntax::mask_shell_delimiters(script, &bash_scope.subshells);
        words::parse_variadics_step(&source, state.literal_backslash)
    });
    if let Some(reason) = syntax_abstention(&parsed) {
        hits.push(unanalyzable(
            1 + state.line_offset,
            String::new(),
            format!("contains {reason}, so invoked repository scripts could not be checked {}. Fix the shell syntax in this step.", paths::proof_target(state.all_scripts)),
        ));
        return;
    }
    let groups = pipeline_groups(&parsed.commands, &bash_scope.subshells);
    let mut ctx = ScanContext::new(dir, state.pipeline);
    for (index, command) in parsed.commands.iter().enumerate() {
        let next_anchor = parsed
            .commands
            .get(index + 1)
            .map_or(usize::MAX, |next| next.anchor);
        ctx.close_groups(index, command.anchor);
        ctx.open_groups(index, &groups[index]);
        let parent = ctx.pipeline.parent();
        let plain_pipeline_stage = command.pipeline && groups[index].is_empty();
        let can_change_parent =
            !command.pipes_to_next && (!plain_pipeline_stage || parent != Some(false));
        let recorded_option = record_bash_uncertainties(
            &mut bash_scope,
            next_anchor,
            can_change_parent,
            &ctx.dir,
            &mut ctx.pipeline,
            &mut ctx.timeline,
            hits,
        );
        let (opens, closes) = control_depth(&command.words);
        ctx.depth += opens as i32;
        if closes > 0 && ctx.conditional_cd {
            ctx.dir = WorkingDir::Dynamic("conditional cd".to_string());
            ctx.timeline
                .push((command.anchor, ctx.dir.clone(), ctx.pipeline));
        }
        let Some((name, at)) = words::command_at(&command.words) else {
            ctx.depth = (ctx.depth - closes as i32).max(0);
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
            if apply_pipeline_setting(setting, can_change_parent, &mut ctx.pipeline, hits) {
                ctx.timeline
                    .push((next_anchor, ctx.dir.clone(), ctx.pipeline));
            }
        }
        if can_change_parent
            && bash_scope
                .directory_functions
                .get(name.as_str())
                .is_some_and(|end| *end <= command.anchor)
        {
            ctx.dir = WorkingDir::Dynamic(format!("directory change in function {name}"));
            ctx.history = Default::default();
            ctx.timeline
                .push((next_anchor, ctx.dir.clone(), ctx.pipeline));
        }
        if is_directory_command(&name, &command.words[at + 1..], command.dynamic) {
            if !can_change_parent {
                ctx.depth = (ctx.depth - closes as i32).max(0);
                continue;
            }
            let is_conditional = ctx.depth > 0
                || (plain_pipeline_stage && parent.is_none())
                || bash_scope.guards_directory(command.anchor, next_anchor);
            if name != "dirs" && !directory_noop(&name, command, at) {
                ctx.conditional_cd = is_conditional;
            }
            ctx.dir = ctx
                .history
                .change(&name, &ctx.dir, command, at, is_conditional);
            if let Some(next) = parsed.commands.get(index + 1) {
                ctx.timeline
                    .push((next.anchor, ctx.dir.clone(), ctx.pipeline));
            }
            ctx.depth = (ctx.depth - closes as i32).max(0);
            continue;
        }
        ctx.depth = (ctx.depth - closes as i32).max(0);
        moved::inspect(&name, command, at, &ctx.dir, state, hits);
    }
    while let Some((change, _)) = bash_scope.take_uncertainty_before(usize::MAX) {
        hits.push(change.hit);
    }
    visit::scan_substitutions(
        &parsed.substitutions,
        &ctx.timeline,
        &bash_scope.directory_functions,
        state,
        hits,
    );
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
