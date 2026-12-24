use super::{
    branches::{join, project},
    types::{Scope, UsingScope},
    walk::Collector,
};
use tree_sitter::Node;

// No successor means that path leaves the method. Keep breaks separate until
// the enclosing switch consumes them, even through nested blocks and choices.
#[derive(Default)]
pub(super) struct Flow {
    pub(super) next: Option<Scope>,
    pub(super) breaks: Option<Scope>,
    pub(super) continues: Option<Scope>,
}

pub(super) fn merge(slot: &mut Option<Scope>, incoming: Option<Scope>) {
    if let Some(state) = incoming {
        if let Some(previous) = slot {
            join(previous, &state);
        } else {
            *slot = Some(state);
        }
    }
}

impl Flow {
    pub(super) fn through(state: Scope) -> Self {
        Self {
            next: Some(state),
            ..Self::default()
        }
    }

    pub(super) fn scoped(mut self, entry: &Scope) -> Self {
        for state in self
            .next
            .iter_mut()
            .chain(&mut self.breaks)
            .chain(&mut self.continues)
        {
            let mut outer = entry.clone();
            project(&mut outer, state);
            *state = outer;
        }
        self
    }
}

fn taint_commands(scope: &mut Scope) {
    for entry in scope.values_mut() {
        if let super::types::Binding::Command(command) = &mut entry.binding {
            command.sql = vec![None];
        }
    }
}

fn taint_flow(flow: &mut Flow) {
    for state in flow
        .next
        .iter_mut()
        .chain(&mut flow.breaks)
        .chain(&mut flow.continues)
    {
        taint_commands(state);
    }
}

impl Collector<'_> {
    pub(super) fn sequence(
        &mut self,
        node: Node<'_>,
        usings: &mut UsingScope,
        entry: Scope,
    ) -> Flow {
        let mut flow = Flow::through(entry.clone());
        let mut conditional_base = None::<Scope>;
        for child in node.named_children(&mut node.walk()) {
            // A local function has its own entry even after a terminating
            // sibling. Only a matching jump can restore straight-line flow.
            let state = flow
                .next
                .take()
                .or_else(|| self.uncertain.target(child, self.state.source));
            let conditional_child = self.intersects_conditional(child);
            let Some(state) = state else {
                if child.kind() == "local_function_statement" {
                    self.walk_element(child, usings, entry.clone());
                } else {
                    self.inventory_dead(child, usings);
                }
                continue;
            };
            if conditional_child {
                // The union parse places mutually exclusive preprocessor branches in
                // one sequence. Never let one branch overwrite another or escape as
                // proven state; inventory each with the same unknown-SQL entry.
                let base = conditional_base.get_or_insert_with(|| {
                    let mut base = state;
                    taint_commands(&mut base);
                    base
                });
                let mut exit = self.walk_element(child, usings, base.clone());
                taint_flow(&mut exit);
                merge(&mut flow.breaks, exit.breaks);
                merge(&mut flow.continues, exit.continues);
                flow.next = Some(base.clone());
                continue;
            }
            conditional_base = None;
            let exit = self.walk_element(child, usings, state);
            merge(&mut flow.breaks, exit.breaks);
            merge(&mut flow.continues, exit.continues);
            flow.next = exit.next;
        }
        if matches!(
            node.kind(),
            "local_declaration_statement" | "global_statement"
        ) {
            flow
        } else {
            flow.scoped(&entry)
        }
    }


    fn intersects_conditional(&self, node: Node<'_>) -> bool {
        let range = node.byte_range();
        self.conditional_ranges
            .iter()
            .any(|region| region.start < range.end && range.start < region.end)
    }

    fn inventory_dead(&mut self, child: Node<'_>, usings: &UsingScope) {
        // Inventory dead calls without giving unreachable SQL a live path.
        let start = self.state.calls.len();
        self.walk_expr(child, usings, &mut Scope::new());
        for call in &mut self.state.calls[start..] {
            call.sql_text = None;
            call.sql_source_positions.clear();
            call.kind = crate::EmbeddedSqlKind::Dynamic;
        }
    }

    pub(super) fn walk_loop(
        &mut self,
        node: Node<'_>,
        usings: &mut UsingScope,
        mut entry: Scope,
    ) -> Flow {
        // An earlier iteration may have written through an alias. Consume both
        // loop jumps here, including continues propagated through a switch.
        super::scope::invalidate_mutations(node, self.state.source, &mut entry);
        let mut inner = entry.clone();
        let mut stopped = None;
        let mut falls = true;
        for child in node.named_children(&mut node.walk()) {
            let mut exit = self.walk_element(child, usings, std::mem::take(&mut inner));
            merge(&mut stopped, exit.breaks);
            merge(&mut exit.next, exit.continues);
            let Some(next) = exit.next else {
                falls = false;
                break;
            };
            inner = next;
        }
        if falls {
            merge(&mut stopped, Some(inner));
        }
        if node.kind() == "do_statement" {
            return Flow {
                next: stopped,
                ..Flow::default()
            }
            .scoped(&entry);
        }
        if let Some(after) = stopped {
            super::scope::retain_unchanged(&mut entry, &after);
        }
        Flow::through(entry)
    }
}
