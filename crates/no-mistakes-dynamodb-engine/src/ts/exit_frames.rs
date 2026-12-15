use super::client_scope::BranchSnapshot;
use super::visit::TsCollector;

pub(super) type ExitFrame = (usize, usize, usize, Vec<BranchSnapshot>);

pub(super) struct DeferredJump {
    pub(super) label: Option<String>,
    pub(super) is_continue: bool,
    pub(super) snap: BranchSnapshot,
}

pub(super) struct FinalizerJumpGate {
    outer_frames: usize,
    pub(super) jumps: Vec<DeferredJump>,
}

pub(super) struct BreakExitFrame {
    pub(super) label: Option<String>,
    pub(super) is_loop: bool,
    pub(super) const_depth: usize,
    pub(super) cmd_depth: usize,
    pub(super) client_depth: usize,
    pub(super) break_exits: Vec<BranchSnapshot>,
    pub(super) continue_exits: Vec<BranchSnapshot>,
}

impl<'a> TsCollector<'a> {
    fn push_exit_frame_into(&self, stack: &mut Vec<ExitFrame>) {
        stack.push((
            self.const_shadow_scopes.len(),
            self.command_var_scopes.len(),
            self.client_var_scopes.len(),
            Vec::new(),
        ));
    }

    fn pop_exit_frame_from(stack: &mut Vec<ExitFrame>) -> Vec<BranchSnapshot> {
        stack
            .pop()
            .map(|(_, _, _, exits)| exits)
            .unwrap_or_default()
    }

    fn record_exit_into(&self, stack: &mut [ExitFrame]) {
        if let Some((const_d, cmd_d, client_d, exits)) = stack.last_mut() {
            let snap = self.snapshot_at_depth(*const_d, *cmd_d, *client_d);
            exits.push(snap);
        }
    }

    pub(super) fn push_return_exit_frame(&mut self) {
        let mut stack = std::mem::take(&mut self.return_exit_frames);
        self.push_exit_frame_into(&mut stack);
        self.return_exit_frames = stack;
    }

    pub(super) fn pop_return_exit_frame(&mut self) -> Vec<BranchSnapshot> {
        Self::pop_exit_frame_from(&mut self.return_exit_frames)
    }

    pub(super) fn record_iife_return_exit(&mut self) {
        let mut stack = std::mem::take(&mut self.return_exit_frames);
        self.record_exit_into(&mut stack);
        self.return_exit_frames = stack;
    }

    pub(super) fn push_throw_exit_frame(&mut self) {
        let mut stack = std::mem::take(&mut self.throw_exit_frames);
        self.push_exit_frame_into(&mut stack);
        self.throw_exit_frames = stack;
    }

    pub(super) fn pop_throw_exit_frame(&mut self) -> Vec<BranchSnapshot> {
        Self::pop_exit_frame_from(&mut self.throw_exit_frames)
    }

    pub(super) fn record_throw_exit(&mut self) {
        let mut stack = std::mem::take(&mut self.throw_exit_frames);
        self.record_exit_into(&mut stack);
        self.throw_exit_frames = stack;
    }

    pub(super) fn push_break_exit_frame(&mut self, label: Option<String>, is_loop: bool) {
        self.break_exit_frames.push(BreakExitFrame {
            label,
            is_loop,
            const_depth: self.const_shadow_scopes.len(),
            cmd_depth: self.command_var_scopes.len(),
            client_depth: self.client_var_scopes.len(),
            break_exits: Vec::new(),
            continue_exits: Vec::new(),
        });
    }

    pub(super) fn pop_break_exit_frame(&mut self) -> (Vec<BranchSnapshot>, Vec<BranchSnapshot>) {
        self.break_exit_frames
            .pop()
            .map(|frame| (frame.break_exits, frame.continue_exits))
            .unwrap_or_default()
    }

    fn record_targeted_break(&mut self, label: Option<&str>, is_continue: bool) {
        let idx = self.break_exit_frames.iter().rposition(|frame| {
            (!is_continue || frame.is_loop)
                && label.is_none_or(|target| frame.label.as_deref() == Some(target))
        });
        let Some(idx) = idx else {
            return;
        };
        let (const_depth, cmd_depth, client_depth) = {
            let frame = &self.break_exit_frames[idx];
            (frame.const_depth, frame.cmd_depth, frame.client_depth)
        };
        let snap = self.snapshot_at_depth(const_depth, cmd_depth, client_depth);
        if self.jump_leaves_finalizer(idx) {
            self.finalizer_jump_gates
                .last_mut()
                .expect("finalizer gate")
                .jumps
                .push(DeferredJump {
                    label: label.map(str::to_owned),
                    is_continue,
                    snap,
                });
            return;
        }
        if is_continue {
            self.break_exit_frames[idx].continue_exits.push(snap);
        } else {
            self.break_exit_frames[idx].break_exits.push(snap);
        }
    }

    pub(super) fn push_finalizer_jump_gate(&mut self) {
        self.finalizer_jump_gates.push(FinalizerJumpGate {
            outer_frames: self.break_exit_frames.len(),
            jumps: Vec::new(),
        });
    }

    pub(super) fn pop_finalizer_jump_gate(&mut self) -> Vec<DeferredJump> {
        self.finalizer_jump_gates
            .pop()
            .map(|gate| gate.jumps)
            .unwrap_or_default()
    }

    fn jump_leaves_finalizer(&self, idx: usize) -> bool {
        self.finalizer_jump_gates
            .last()
            .is_some_and(|gate| idx < gate.outer_frames)
    }

    pub(super) fn record_break_exit(&mut self, label: Option<&str>) {
        self.record_targeted_break(label, false);
    }

    pub(super) fn record_continue_exit(&mut self, label: Option<&str>) {
        self.record_targeted_break(label, true);
    }
}
