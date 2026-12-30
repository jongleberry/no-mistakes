use super::literals::unwrap_ast;
use crate::flow_index::cursor_loop::{join_live_cursor, CursorExit};
use crate::flow_index::FlowIndex;
use oxc_ast::ast::{Expression, SwitchStatement};
use oxc_ast_visit::Visit;
use rustc_hash::FxHashMap;

impl FlowIndex {
    pub(super) fn record_switch_break(&mut self, label: Option<&str>) -> bool {
        if let Some(name) = label {
            let Some((_, span)) = self.labels.iter().rev().find(|(id, _)| id == name) else {
                return false;
            };
            let span = *span;
            let found = self
                .cursor_flow
                .switch_breaks
                .iter()
                .rposition(|(s, _)| *s == span);
            let Some(idx) = found else {
                return false;
            };
            if self.cursor_flow.live {
                let exit = self.snapshot_cursor();
                self.cursor_flow.switch_breaks[idx].1.push(exit);
                self.cursor_flow.live = false;
            }
            if let Some(paths) = self.batch_paths() {
                paths.unsupported = true;
                paths.break_to(None);
            }
            return true;
        }
        if self.switch_loop != self.current {
            return false;
        }
        if self.current.is_none() {
            self.capture_cursor_switch_break();
        } else if self.cursor_flow.live {
            let exit = self.snapshot_cursor();
            if let Some((_, exits)) = self.cursor_flow.switch_breaks.last_mut() {
                exits.push(exit);
            }
            self.cursor_flow.live = false;
        }
        if let Some(paths) = self.batch_paths() {
            if let Some(exits) = paths.switches.last_mut() {
                exits.append(&mut paths.live);
            }
        }
        true
    }

    pub(super) fn walk_batch_switch(&mut self, stmt: &SwitchStatement<'_>) {
        if self.current.is_none() {
            self.walk_cursor_switch(stmt);
            return;
        }
        self.visit_expression(&stmt.discriminant);
        let Some(paths) = self.batch_paths() else {
            return;
        };
        paths.switches.push(Vec::new());
        let entry = std::mem::take(&mut paths.live);
        let entry_live = self.cursor_flow.live;
        let mut test_cursor = self.snapshot_cursor();
        self.cursor_flow
            .switch_breaks
            .push((stmt.span.start as usize, Vec::new()));
        let mut fallthrough: Option<CursorExit> = None;
        self.push();
        let mut has_default = false;
        for case in &stmt.cases {
            has_default |= case.test.is_none();
            if let Some(test) = &case.test {
                self.mutations = test_cursor.mutations;
                self.cursor_flow.keys = test_cursor.keys;
                self.cursor_flow.live = entry_live;
                self.visit_expression(test);
                test_cursor = self.snapshot_cursor();
                if let Some(paths) = self.batch_paths() {
                    paths.unsupported |= !matches!(
                        unwrap_ast(test),
                        Expression::StringLiteral(_)
                            | Expression::NumericLiteral(_)
                            | Expression::BooleanLiteral(_)
                            | Expression::NullLiteral(_)
                    );
                }
            }
            self.mutations = test_cursor.mutations.clone();
            self.cursor_flow.keys = test_cursor.keys.clone();
            self.cursor_flow.live = entry_live;
            if let Some(ft) = fallthrough.take() {
                self.cursor_flow.live = join_live_cursor(
                    &mut self.mutations,
                    &mut self.cursor_flow.keys,
                    self.cursor_flow.live,
                    ft.mutations,
                    ft.keys,
                    true,
                );
            }
            // Each case can match directly or be reached by fallthrough.
            self.batch_join(entry.clone());
            for statement in &case.consequent {
                self.visit_statement(statement);
            }
            fallthrough = self.cursor_flow.live.then(|| self.snapshot_cursor());
        }
        self.pop();
        let cursor_breaks = self
            .cursor_flow
            .switch_breaks
            .pop()
            .map(|(_, exits)| exits)
            .unwrap_or_default();
        let (mut out_muts, mut out_keys, mut out_live) = fallthrough.map_or_else(
            || (FxHashMap::default(), FxHashMap::default(), false),
            |ft| (ft.mutations, ft.keys, true),
        );
        if !has_default && entry_live {
            out_live = join_live_cursor(
                &mut out_muts,
                &mut out_keys,
                out_live,
                test_cursor.mutations,
                test_cursor.keys,
                true,
            );
        }
        for brk in cursor_breaks {
            out_live = join_live_cursor(
                &mut out_muts,
                &mut out_keys,
                out_live,
                brk.mutations,
                brk.keys,
                true,
            );
        }
        self.mutations = out_muts;
        self.cursor_flow.keys = out_keys;
        self.cursor_flow.live = out_live;
        if !has_default {
            self.batch_join(entry);
        }
        if let Some(paths) = self.batch_paths() {
            let exits = paths.switches.pop().expect("switch exit frame");
            paths.join(exits);
        }
    }
}
