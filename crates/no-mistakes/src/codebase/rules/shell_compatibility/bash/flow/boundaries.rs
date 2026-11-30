use super::{
    super::{
        frames::{has_dead_arm, Group},
        guard::Leave,
        state::ArrayState,
        write_sets::WriteSets,
    },
    Boundary, Flow, Frame,
};
use crate::fx::FxHashMap;

impl<'a> Flow<'a> {
    pub(super) fn handle_boundary(
        &mut self,
        index: usize,
        outgoing: Boundary<'a>,
        empty: bool,
        redirected: bool,
        write_sets: &WriteSets,
        analyze: &mut impl FnMut(usize, &mut super::State, &mut Vec<Frame<'a>>),
    ) -> bool {
        use Boundary::{And, End, Or, Other};
        match outgoing {
            Boundary::Unanalyzable(line) => {
                self.unanalyzable.push((
                    line,
                    "unmodeled inline subshell or group syntax; rewrite the guard as a top-level test or guard the expansion with ${name[@]+...}".into(),
                ));
                self.reset_list();
            }
            Boundary::Open {
                isolated,
                function,
                enters_function,
                line,
            } => {
                if let Some(Frame::If(branch)) = self.frames.last_mut() {
                    branch.invalidate_condition();
                }
                self.observe_statement(Leave::None);
                let brace_function = if let Some((name, brace_body)) = function {
                    if matches!(name, ":" | "true" | "false") {
                        for frame in &mut self.frames {
                            if let Frame::Repeat(repeat) = frame {
                                repeat.invalidate_infinite();
                            }
                        }
                    }
                    self.ensure_isolated_snapshot();
                    let first = *self.seen_functions.entry(name).or_insert(index);
                    if first != index {
                        self.redefined_functions.insert(name);
                        self.clear_function(name);
                        self.unanalyzable.push((
                            line,
                            format!(
                                "function `{name}` is redefined; cannot soundly prove array safety across redefinitions"
                            ),
                        ));
                    }
                    self.live_functions.insert(name, index);
                    brace_body.then_some(name)
                } else {
                    None
                };
                let mut before = self.state.clone();
                if enters_function {
                    self.state.nounset_effect = None;
                    self.state.nounset_revision = 0;
                    self.state.clear_current_locals();
                    self.state.forget_nonempty_for_function(index, write_sets);
                } else if matches!(self.incoming, And | Or) {
                    if let Some(guard) = self.pending {
                        self.state.set_known(guard.name, ArrayState::Empty);
                    }
                    self.state.mark_guarded_maybe();
                }
                if !enters_function {
                    if let Some(close) = write_sets.group_redirections(index) {
                        analyze(close, &mut self.state, &mut self.frames);
                        if !isolated {
                            write_sets.apply_redirection_writes(close, &mut before);
                        }
                    }
                }
                self.frames.push(Frame::Group(Box::new(Group {
                    open_index: index,
                    before,
                    isolated,
                    optional: self.incoming != End,
                    function: brace_function,
                    definition_name: function.map(|(name, _)| name),
                    enters_function,
                    deferred_expansions: super::DeferredExpansions::default(),
                    guard: self.pending,
                    leave: Leave::None,
                    return_true: None,
                    return_empty: None,
                    return_nounset: None,
                    first_return_nounset_revision: None,
                    escapes_loop: false,
                    saved_fns: None,
                    unset_fns: FxHashMap::default(),
                    dynamic_fn_unset: false,
                    pending_calls: Vec::new(),
                })));
                self.reset_list();
            }
            Boundary::Close { completes_list } => {
                self.close_group(
                    index,
                    empty,
                    redirected,
                    completes_list,
                    write_sets,
                    analyze,
                );
                self.reset_list();
            }
            Boundary::CaseArm(kind) if empty => {
                if let Some(Frame::Case(case)) = self.frames.last_mut() {
                    case.arm_end(kind, &mut self.state);
                }
                self.reset_list();
            }
            _ if empty => {
                if matches!(outgoing, And | Or | Other) {
                    self.incoming = outgoing;
                    self.pending = None;
                    self.pending_cond = None;
                }
            }
            _ => return false,
        }
        true
    }

    fn close_group(
        &mut self,
        index: usize,
        empty: bool,
        redirected: bool,
        completes_list: bool,
        write_sets: &WriteSets,
        analyze: &mut impl FnMut(usize, &mut super::State, &mut Vec<Frame<'a>>),
    ) {
        if !empty && !has_dead_arm(&self.frames) {
            if let Some(Frame::Group(group)) = self.frames.last() {
                if group.enters_function {
                    let mut redir = group.before.clone();
                    redir.nounset_effect = None;
                    redir.clear_current_locals();
                    redir.forget_nonempty_for_function(group.open_index, write_sets);
                    analyze(index, &mut redir, &mut self.frames);
                }
            }
        }
        if let Some(Frame::Group(mut group)) = self.frames.pop() {
            if let Some(saved) = group.saved_fns.take() {
                self.restore_fns(saved);
            }
            if let Some(name) = group.definition_name.filter(|name| {
                self.frames.is_empty() && !self.redefined_functions.contains(name)
            }) {
                self.deferred_expansions.insert(
                    group.open_index,
                    std::mem::take(&mut group.deferred_expansions),
                );
                if group.function.is_some() {
                    self.record_function_summary(
                        name, &group, index, redirected, write_sets,
                    );
                } else {
                    self.isolated_deferred.insert(name, group.open_index);
                }
            }
            let leave = group.finish(&mut self.state, completes_list, redirected);
            if leave.is_leaving() {
                self.observe_statement(leave);
            }
        }
    }

    pub(super) fn reset_list(&mut self) {
        self.incoming = Boundary::End;
        self.pending = None;
        self.pending_cond = None;
    }

    pub(super) fn record_function_return(&mut self) {
        for frame in self.frames.iter_mut().rev() {
            if let Frame::Group(group) = frame {
                if group.function.is_some() {
                    group.record_return(&self.state);
                    return;
                }
                if group.isolated {
                    return;
                }
            }
        }
    }
}
