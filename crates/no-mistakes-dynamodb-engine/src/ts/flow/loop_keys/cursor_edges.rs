use crate::flow_index::cursor_loop::{join_cursor_state, join_live_cursor, CursorExit};
use crate::flow_index::FlowIndex;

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
        }
    }

    pub(in crate::ts) fn save_cursor_break(&mut self, label: Option<&str>) {
        if !self.cursor_flow.live {
            return;
        }
        if let Some(key) = self.cursor_exit_target(label) {
            let exit = self.snapshot_cursor();
            self.loops.entry(key).or_default().cursor.exits.push(exit);
            self.cursor_flow.live = false;
        }
    }

    pub(in crate::ts) fn save_cursor_continue(&mut self, label: Option<&str>) {
        if !self.cursor_flow.live {
            return;
        }
        if let Some(key) = self.cursor_exit_target(label) {
            let edge = self.snapshot_cursor();
            self.loops
                .entry(key)
                .or_default()
                .cursor
                .continues
                .push(edge);
            self.cursor_flow.live = false;
        }
    }

    pub(in crate::ts) fn save_cursor_exit(&mut self) {
        if !self.cursor_flow.live {
            return;
        }
        let exit = self.snapshot_cursor();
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

    pub(in crate::ts) fn install_loop_exits(&mut self, keep_fallthrough: bool) {
        let exits = self
            .active()
            .map(|scope| std::mem::take(&mut scope.cursor.exits))
            .unwrap_or_default();
        let mut live = keep_fallthrough && self.cursor_flow.live;
        if !live {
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
