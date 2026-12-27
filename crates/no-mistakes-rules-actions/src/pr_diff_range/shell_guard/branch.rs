use super::control::keyword;
use super::scan;
use super::{BranchState, GuardScan};

enum Phase {
    InCondition {
        cond_start: usize,
        cond_cmd_idx: usize,
        prev_already_taken: bool,
    },
    InBranch {
        body_start: usize,
        excluded: bool,
    },
}

impl GuardScan<'_> {
    pub(super) fn scan_if(&mut self, start_idx: usize) -> Option<usize> {
        let mut phase = Phase::InCondition {
            cond_start: self.positions[self.commands[start_idx].anchor],
            cond_cmd_idx: start_idx,
            prev_already_taken: false,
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
                Phase::InCondition {
                    cond_start,
                    cond_cmd_idx,
                    prev_already_taken,
                } => {
                    if state.depth == 0 && keyword(slice) == "then" {
                        let empty = self.empty_test(cond_cmd_idx, idx);
                        if empty.is_some() {
                            pending.push(cond_start..cmd_start);
                        }
                        empty_branch = empty == Some(true) && cond_cmd_idx == start_idx;
                        let excluded = if let Some(is_empty) = empty {
                            let excluded = prev_already_taken || !is_empty;
                            already_taken |= is_empty;
                            excluded
                        } else {
                            self.judge_condition(
                                cond_start,
                                cond_cmd_idx,
                                idx,
                                cmd_start,
                                prev_already_taken,
                                &mut already_taken,
                            )
                        };
                        if empty_branch {
                            exits = self.plain_exit(idx, true);
                        }
                        let body_start = if prev_already_taken {
                            cond_start
                        } else {
                            cmd_start
                        };
                        if !self.consume_after(idx, "then", !excluded, &mut state) {
                            return None;
                        }
                        phase = Phase::InBranch {
                            body_start,
                            excluded,
                        };
                    } else if !self.consume_nested(idx, !prev_already_taken, &mut state) {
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
                                phase = Phase::InCondition {
                                    cond_start: cmd_start,
                                    cond_cmd_idx: idx,
                                    prev_already_taken: already_taken,
                                };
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
        let next = if exits && self.unconditional(start) && !slice.contains(['|', '&', '<', '>']) {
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
