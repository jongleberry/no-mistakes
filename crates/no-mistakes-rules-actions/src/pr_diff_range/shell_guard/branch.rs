use super::control::keyword;
use super::scan;
use super::{BranchState, GuardScan};

enum Phase {
    InCondition { cond_cmd_idx: usize },
    InBranch { body_start: usize, excluded: bool },
}

struct Branch {
    body_start: usize,
    excluded: bool,
    empty_branch: bool,
    exits: bool,
}

impl GuardScan<'_> {
    pub(super) fn scan_if(&mut self, start_idx: usize) -> Option<usize> {
        let mut phase = Phase::InCondition {
            cond_cmd_idx: start_idx,
        };
        let mut already_taken = false;
        let mut empty_branch = false;
        let mut exits = false;
        let mut saw_else = false;
        let mut state = BranchState {
            depth: 0,
            in_double_bracket: false,
        };
        if self.has_arithmetic_at(start_idx)
            || !self.consume_after(start_idx, "if", true, &mut state)
        {
            return None;
        }
        let mut pending = Vec::new();
        let mut idx = start_idx + 1;
        while idx < self.commands.len() {
            let cmd = &self.commands[idx];
            let cmd_start = self.positions[cmd.anchor];
            let slice = self.slice(idx);
            let closing_outer = matches!(phase, Phase::InBranch { .. })
                && state.depth == 0
                && keyword(slice) == "fi";
            if !closing_outer && self.has_arithmetic_at(idx) {
                return None;
            }
            match phase {
                Phase::InCondition { cond_cmd_idx } => {
                    if state.depth == 0 && keyword(slice) == "then" {
                        let branch = self.enter_branch(
                            start_idx,
                            cond_cmd_idx,
                            idx,
                            &mut already_taken,
                            &mut pending,
                        );
                        empty_branch = branch.empty_branch;
                        exits |= branch.exits;
                        let excluded = branch.excluded;
                        if !self.consume_after(idx, "then", !excluded, &mut state) {
                            return None;
                        }
                        phase = Phase::InBranch {
                            body_start: branch.body_start,
                            excluded,
                        };
                    } else if !self.consume_nested(idx, !already_taken, &mut state) {
                        return None;
                    }
                }
                Phase::InBranch {
                    body_start,
                    excluded,
                } => {
                    if state.depth > 0 {
                        if !self.consume_nested(idx, !excluded, &mut state) {
                            return None;
                        }
                    } else {
                        match keyword(slice) {
                            "elif" if !saw_else => {
                                if excluded {
                                    pending.push(body_start..cmd_start);
                                }
                                if !self.consume_after(idx, "elif", !already_taken, &mut state) {
                                    return None;
                                }
                                phase = Phase::InCondition { cond_cmd_idx: idx };
                            }
                            "else" if !saw_else => {
                                if excluded {
                                    pending.push(body_start..cmd_start);
                                }
                                empty_branch = false;
                                saw_else = true;
                                if !self.consume_after(idx, "else", !already_taken, &mut state) {
                                    return None;
                                }
                                phase = Phase::InBranch {
                                    body_start: cmd_start,
                                    excluded: already_taken,
                                };
                            }
                            "fi" => {
                                if excluded {
                                    pending.push(body_start..cmd_start);
                                }
                                return Some(self.finish_if(start_idx, idx, exits, pending));
                            }
                            _ => {
                                exits |= empty_branch && self.plain_exit(idx, false);
                                let range = self.slice_range(idx);
                                if !self.consume_body(range, &cmd.words, !excluded, &mut state) {
                                    return None;
                                }
                            }
                        }
                    }
                }
            }
            idx += 1;
        }
        None
    }

    fn enter_branch(
        &self,
        start: usize,
        condition: usize,
        then: usize,
        already_taken: &mut bool,
        pending: &mut Vec<std::ops::Range<usize>>,
    ) -> Branch {
        let cond_start = self.positions[self.commands[condition].anchor];
        let then_start = self.positions[self.commands[then].anchor];
        let taken = *already_taken;
        let empty = self.empty_test(condition, then);
        let excluded = if let Some(is_empty) = empty {
            pending.push(cond_start..then_start);
            *already_taken |= is_empty;
            taken || !is_empty
        } else {
            self.judge_condition(
                cond_start,
                condition,
                then,
                then_start,
                taken,
                already_taken,
            )
        };
        let empty_branch = empty == Some(true) && condition == start;
        Branch {
            body_start: if taken { cond_start } else { then_start },
            excluded,
            empty_branch,
            exits: empty_branch && self.plain_exit(then, true),
        }
    }

    fn finish_if(
        &mut self,
        start: usize,
        idx: usize,
        exits: bool,
        mut pending: Vec<std::ops::Range<usize>>,
    ) -> usize {
        let range = self.slice_range(idx);
        let slice = self.slice(idx);
        let fi_end = range.end - slice.len() + 2;
        let next = if exits
            && self.unconditional(start)
            && self.plain_command(idx)
            && matches!(self.commands[idx].words.as_slice(), [word] if word.text == "fi")
        {
            pending.push(fi_end..self.script.len());
            self.commands.len()
        } else {
            if self.has_complex_expansion(fi_end..range.end)
                || scan::has_arithmetic_in_range(self.script, fi_end..range.end, &self.heredocs)
            {
                self.mutated_all = true;
            }
            idx + 1
        };
        self.excluded.extend(pending);
        next
    }
}
