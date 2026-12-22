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
            breaks: None,
        }
    }

    pub(super) fn scoped(mut self, entry: &Scope) -> Self {
        for state in self.next.iter_mut().chain(&mut self.breaks) {
            let mut outer = entry.clone();
            project(&mut outer, state);
            *state = outer;
        }
        self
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
        for child in node.named_children(&mut node.walk()) {
            let Some(state) = flow.next.take() else { break };
            let exit = self.statement(child, usings, state);
            merge(&mut flow.breaks, exit.breaks);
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
}
