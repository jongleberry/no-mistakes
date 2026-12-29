use super::super::flow::Flow;
use super::super::{Reader, Scope};
use super::{conditional, merge_path, safety};
use ruff_python_ast::{ExceptHandler, StmtIf, StmtMatch, StmtTry, StmtWhile};
use ruff_text_size::{Ranged, TextSize};

impl<'a> Scope<'a, '_> {
    pub(super) fn scan_if(
        &mut self,
        reader: &mut Reader,
        branch: &'a StmtIf,
        guard: Option<TextSize>,
        flow: &mut Flow<'a>,
    ) -> bool {
        let entry_imports = reader.imports.clone();
        let entry_flow = flow.clone();
        let arms = reader.arms(branch);
        let definite = arms.last().is_some_and(|arm| !arm.guarded);
        let mut joined = None;
        for arm in arms {
            if arm.condition != Some(false) {
                let mut arm_flow = entry_flow.clone();
                self.scan(
                    reader,
                    arm.body,
                    if arm.guarded || arm.condition.is_none() {
                        arm.body.first().map(Ranged::start).or(guard)
                    } else {
                        guard
                    },
                    &mut arm_flow,
                );
                merge_path(&mut joined, arm_flow);
            }
            if !arm.guarded && arm.condition == Some(true) {
                break;
            }
            reader.imports.clone_from(&entry_imports);
        }
        if let Some(joined) = joined {
            *flow = joined;
        }
        definite
    }

    pub(super) fn scan_try(
        &mut self,
        reader: &mut Reader,
        t: &'a StmtTry,
        guard: Option<TextSize>,
        flow: &mut Flow<'a>,
    ) {
        let entry_imports = reader.imports.clone();
        let entry_flow = flow.clone();
        let body_safe = safety::body_cannot_raise(&t.body, &mut entry_flow.clone());
        let mut complete = entry_flow.clone();
        let body_guard = if body_safe {
            guard
        } else {
            conditional(&t.body, guard)
        };
        self.scan(reader, &t.body, body_guard, &mut complete);
        self.scan(reader, &t.orelse, body_guard, &mut complete);
        let mut joined = complete.clone();
        if !body_safe {
            joined = entry_flow;
            joined.merge(&complete);
            for ExceptHandler::ExceptHandler(handler) in &t.handlers {
                reader.imports.clone_from(&entry_imports);
                let mut handler_flow = complete.clone();
                self.scan(
                    reader,
                    &handler.body,
                    conditional(&handler.body, guard),
                    &mut handler_flow,
                );
                joined.merge(&handler_flow);
            }
        }
        reader.imports = entry_imports;
        reader.bind_try(t);
        *flow = joined;
        self.scan(reader, &t.finalbody, guard, flow);
    }

    pub(super) fn scan_while(
        &mut self,
        reader: &mut Reader,
        loop_: &'a StmtWhile,
        guard: Option<TextSize>,
        flow: &mut Flow<'a>,
    ) {
        let condition = reader.truth(&loop_.test);
        if condition == Some(false) {
            self.scan(reader, &loop_.orelse, guard, flow);
            return;
        }
        let entry = flow.clone();
        let mut joined = entry.clone();
        let mut body_flow = entry.clone();
        self.scan(
            reader,
            &loop_.body,
            conditional(&loop_.body, guard),
            &mut body_flow,
        );
        joined.merge(&body_flow);
        let mut else_flow = entry;
        self.scan(
            reader,
            &loop_.orelse,
            conditional(&loop_.orelse, guard),
            &mut else_flow,
        );
        joined.merge(&else_flow);
        *flow = joined;
    }

    pub(super) fn scan_match(
        &mut self,
        reader: &mut Reader,
        branch: &'a StmtMatch,
        guard: Option<TextSize>,
        flow: &mut Flow<'a>,
    ) {
        let entry = flow.clone();
        let mut joined = None;
        let imports = reader.imports.clone();
        let mut exits = None;
        let mut exhaustive = false;
        for case in &branch.cases {
            if exhaustive {
                break;
            }
            reader.imports.clone_from(&imports);
            let mut case_flow = entry.clone();
            self.scan(
                reader,
                &case.body,
                conditional(&case.body, guard),
                &mut case_flow,
            );
            if let Some(agreed) = &mut exits {
                super::super::super::marks::merge(agreed, &reader.imports);
            } else {
                exits = Some(reader.imports.clone());
            }
            merge_path(&mut joined, case_flow);
            exhaustive = case.guard.is_none() && case.pattern.is_irrefutable();
        }
        reader.imports = exits.unwrap_or_default();
        if !exhaustive {
            super::super::super::marks::merge(&mut reader.imports, &imports);
            if let Some(joined) = &mut joined {
                joined.merge(&entry);
            } else {
                joined = Some(entry);
            }
        }
        if let Some(joined) = joined {
            *flow = joined;
        }
    }
}
