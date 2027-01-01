use crate::flow_index::cursor_loop::{join_cursor_state, join_live_cursor, CursorExit};
use crate::flow_index::FlowIndex;
use oxc_span::Span;
use rustc_hash::FxHashSet;

impl FlowIndex {
    pub(in crate::ts) fn cursor_exit_target(&self, label: Option<&str>) -> Option<usize> {
        match label {
            Some(name) => self
                .labels
                .iter()
                .rev()
                .find(|(id, _)| id == name)
                .map(|(_, key)| *key)
                .filter(|key| self.loops.contains_key(key)),
            None => self.current,
        }
    }

    pub(in crate::ts) fn snapshot_cursor(&self) -> CursorExit {
        CursorExit {
            mutations: self.mutations.clone(),
            keys: self.cursor_flow.keys.clone(),
            is_entry_skip: false,
        }
    }

    fn save_cursor_jump(&mut self, label: Option<&str>, is_continue: bool) {
        if !self.cursor_flow.live {
            return;
        }
        if let Some(key) = self.cursor_exit_target(label) {
            let edge = self.snapshot_cursor();
            let cursor = &mut self.loops.entry(key).or_default().cursor;
            if is_continue {
                cursor.continues.push(edge);
            } else {
                cursor.exits.push(edge);
            }
            self.cursor_flow.live = false;
        }
    }

    pub(in crate::ts) fn save_cursor_break(&mut self, label: Option<&str>) {
        self.save_cursor_jump(label, false);
    }

    pub(in crate::ts) fn save_cursor_continue(&mut self, label: Option<&str>) {
        self.save_cursor_jump(label, true);
    }

    pub(in crate::ts) fn save_cursor_exit(&mut self) {
        if !self.cursor_flow.live {
            return;
        }
        let mut exit = self.snapshot_cursor();
        exit.is_entry_skip = true;
        if let Some(scope) = self.active() {
            scope.cursor.exits.push(exit);
        }
    }

    pub(in crate::ts) fn merge_loop_continues(&mut self) -> Option<CursorExit> {
        let continues = self
            .active()
            .map(|scope| std::mem::take(&mut scope.cursor.continues))
            .unwrap_or_default();
        let mut merged = self.cursor_flow.live.then(|| self.snapshot_cursor());
        for edge in continues {
            merged = join_opt_exit(merged, Some(edge));
        }
        merged
    }

    pub(in crate::ts) fn install_loop_exits(&mut self, body_span: Span, keep_fallthrough: bool) {
        let mut exits = self
            .active()
            .map(|scope| std::mem::take(&mut scope.cursor.exits))
            .unwrap_or_default();
        let mut live = keep_fallthrough && self.cursor_flow.live;
        let range = body_span.start as usize..body_span.end as usize;
        let mut loop_calls = FxHashSet::default();
        if live {
            loop_calls.extend(self.mutations.keys().copied().filter(|c| range.contains(c)));
        }
        for exit in &exits {
            if !exit.is_entry_skip {
                loop_calls.extend(exit.mutations.keys().copied().filter(|c| range.contains(c)));
            }
        }
        for exit in &mut exits {
            if exit.is_entry_skip {
                for &call in &loop_calls {
                    exit.mutations.entry(call).or_default().cursor_absent = true;
                }
            }
        }
        if !live {
            if exits.is_empty() {
                for (&call, fields) in &self.mutations {
                    if fields.owes_key()
                        && !self.calls.get(&call).is_some_and(|c| c.helper_received_key)
                    {
                        self.calls.entry(call).or_default().exit_owes_key = true;
                    }
                }
            }
            self.mutations.clear();
            self.cursor_flow.keys.clear();
        }
        for exit in exits {
            live = join_live_cursor(
                &mut self.mutations,
                &mut self.cursor_flow.keys,
                live,
                exit.mutations,
                exit.keys,
                true,
            );
        }
        self.cursor_flow.live = live;
    }
}

pub(super) fn join_opt_exit(a: Option<CursorExit>, b: Option<CursorExit>) -> Option<CursorExit> {
    match (a, b) {
        (Some(mut a), Some(b)) => {
            join_cursor_state(&mut a.mutations, &mut a.keys, b.mutations, b.keys);
            Some(a)
        }
        (a, None) | (None, a) => a,
    }
}
