use super::{
    super::{
        super::lex::{Boundary, Word},
        frames::Frame,
        loop_frame::LoopPass,
    },
    Flow,
};
use crate::fx::FxHashMap;

pub(super) fn is_infinite_loop(
    keyword: &str,
    rest: &[&Word<'_>],
    seen_functions: &FxHashMap<&str, usize>,
) -> bool {
    match (keyword, rest) {
        ("while", [word]) => {
            matches!(word.raw, ":" | "true") && !seen_functions.contains_key(word.raw)
        }
        ("until", [word]) => word.raw == "false" && !seen_functions.contains_key("false"),
        _ => false,
    }
}

pub(super) fn for_has_literal_item(rest: &[&Word<'_>]) -> bool {
    rest.get(1).is_some_and(|word| word.raw == "in") && rest[2..].iter().any(|word| !word.dynamic)
}

impl<'a> Flow<'a> {
    pub(super) fn finish_loop(&mut self, line: usize, outgoing: Boundary<'a>, redirected: bool) {
        let Some(Frame::Repeat(repeat)) = self.frames.last_mut() else {
            self.unanalyzable.push((
                line,
                "unmatched `done` without an enclosing loop; cannot soundly prove array safety"
                    .into(),
            ));
            return;
        };
        let exhausted = match repeat.next_pass(&mut self.state, self.loop_replays_left > 0) {
            LoopPass::Replay(restart) => {
                self.loop_replays_left -= 1;
                self.reset_list();
                self.restart = Some(restart);
                return;
            }
            LoopPass::Exhausted => {
                self.unanalyzable.push((
                    line,
                    "file-wide Bash loop replay budget exhausted; cannot prove array safety on later iterations".into(),
                ));
                true
            }
            LoopPass::Stable => false,
        };
        if let Some(Frame::Repeat(repeat)) = self.frames.pop() {
            let leave = repeat.finish(
                &mut self.state,
                outgoing == Boundary::Other || redirected,
                exhausted,
            );
            if leave.is_leaving() {
                self.observe_statement(leave);
            }
        }
    }

    pub(super) fn record_loop_jump(&mut self, levels: Option<usize>, is_break: bool) {
        let Some(mut remaining) = levels else {
            for frame in self.frames.iter_mut().rev() {
                match frame {
                    Frame::Repeat(repeat) => {
                        if is_break {
                            repeat.record_break(&self.state);
                        } else {
                            repeat.record_continue(&self.state);
                        }
                    }
                    Frame::Group(group) if group.isolated => {
                        if group.function.is_some() {
                            group.escapes_loop = true;
                        }
                        break;
                    }
                    _ => {}
                }
            }
            return;
        };
        if remaining == 0 {
            return;
        }
        let mut target = None;
        for (index, frame) in self.frames.iter_mut().enumerate().rev() {
            match frame {
                Frame::Repeat(_) => {
                    target = Some(index);
                    remaining -= 1;
                    if remaining == 0 {
                        break;
                    }
                }
                Frame::Group(group) if group.isolated => {
                    if group.function.is_some() {
                        group.escapes_loop = true;
                    }
                    break;
                }
                _ => {}
            }
        }
        if let Some(Frame::Repeat(repeat)) = target.and_then(|i| self.frames.get_mut(i)) {
            if is_break {
                repeat.record_break(&self.state);
            } else {
                repeat.record_continue(&self.state);
            }
        }
    }
}
