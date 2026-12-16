use super::{clone_at, reset_at, union_holds, Exit, Exits, Flow, Hold};
use oxc_ast::ast::{BindingPattern, TryStatement};

impl Flow<'_> {
    pub(in crate::extract) fn cover_try(
        &mut self,
        stmt: &TryStatement<'_>,
        active: &mut Vec<Hold>,
        exits: &mut Exits,
    ) -> bool {
        let track_outer_throws = self.track_throws;
        self.track_throws = true;
        let mut paths = Exits::default();
        let mut normal = self.list(&stmt.block.body, active, &mut paths);
        let at = stmt.span.end;
        if let Some(handler) = &stmt.handler {
            if let Some(caught) = paths.take(Exit::Throw) {
                let mut caught = reset_at(caught, handler.body.span.start);
                if handler.param.as_ref().is_some_and(|param| {
                    !matches!(param.pattern, BindingPattern::BindingIdentifier(_))
                }) {
                    paths.add(Exit::Throw, &caught, handler.body.span.start);
                }
                let locals = handler
                    .param
                    .iter()
                    .flat_map(|param| param.pattern.get_binding_identifiers())
                    .map(|id| id.name.as_str())
                    .collect();
                if self.scoped(
                    None,
                    locals,
                    at,
                    &mut caught,
                    &mut paths,
                    |flow, holds, exits| flow.list(&handler.body.body, holds, exits),
                ) {
                    *active = union_holds(std::mem::take(active), caught, at);
                    normal = true;
                }
            } else {
                // The catch body still needs ownership of any checkouts it contains.
                self.list(&handler.body.body, &mut Vec::new(), &mut Exits::default());
            }
        }
        self.track_throws = track_outer_throws;
        if let Some(finalizer) = &stmt.finalizer {
            let start = finalizer.span.start;
            // Keep normal and abrupt paths separate. A returning branch can
            // lose an alias that still identifies the client on fallthrough.
            // Only the first input can recursively split again. On a replay
            // join nested inputs conservatively so depth cannot multiply walks.
            let replay = self.replaying_finalizer;
            if replay {
                let joined = paths
                    .0
                    .iter()
                    .fold(clone_at(active, start), |all, (_, holds)| {
                        union_holds(all, clone_at(holds, start), start)
                    });
                for (_, holds) in &mut paths.0 {
                    holds.clone_from(&joined);
                }
                if normal {
                    *active = joined;
                }
            }
            let mut results = Vec::new();
            let mut finish = |holds: &mut Vec<Hold>| {
                let input = reset_at(std::mem::take(holds), start);
                // Equivalent inputs need only one walk, including nested finally blocks.
                for (before, after, falls_through) in &results {
                    if before == &input {
                        holds.clone_from(after);
                        return *falls_through;
                    }
                }
                holds.clone_from(&input);
                self.replaying_finalizer = replay || !results.is_empty();
                let falls_through = self.list(&finalizer.body, holds, exits);
                results.push((input, holds.clone(), falls_through));
                falls_through
            };
            if normal {
                normal = finish(active);
            }
            paths.0.retain_mut(|(_, holds)| finish(holds));
            self.replaying_finalizer = replay;
            // An async return adopts its value only after synchronous cleanup.
            // Keep the closing brace covered for surviving return paths alone.
            for (_, holds) in paths.0.iter().filter(|(exit, _)| *exit == Exit::Return) {
                self.cover_until(&mut clone_at(holds, at - 1), at);
            }
        }
        exits.append(paths, at);
        *active = reset_at(std::mem::take(active), at);
        normal
    }
}
