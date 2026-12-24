//! Record a use for the object that its name holds at that place.

use super::{Object, Place, Use, Uses};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::Expression;

impl Uses<'_> {
    pub(super) fn place(&self) -> Place {
        Place {
            function: self.functions.last().copied().unwrap_or_default(),
            loops: self.loops.clone(),
        }
    }

    pub(super) fn note(&mut self, name: &str, used: Use) {
        let found = self
            .scopes
            .iter()
            .rev()
            .find_map(|(_, scope)| scope.get(name));
        match found {
            Some(Some(object)) => self.objects[*object].note(used),
            Some(None) => {}
            None => {
                let scope = self.scopes.last().map(|(id, _)| *id).unwrap_or_default();
                self.early
                    .entry(name.to_string())
                    .or_default()
                    .push((scope, used));
            }
        }
    }

    /// Consume the parked uses the closing scope's bindings resolve. Only a use
    /// inside it can mean its binding; one in a sibling stays parked for the
    /// scope its own chain reaches.
    pub(super) fn close_scope(
        &mut self,
        id: u64,
        bindings: crate::fx::FxHashMap<String, Option<usize>>,
    ) {
        for (name, object) in bindings {
            let Some(parked) = self.early.get_mut(&name) else {
                continue;
            };
            let parked = std::mem::take(parked);
            let mut keep = Vec::new();
            for (scope, used) in parked {
                if self.reaches(scope, id) {
                    if let Some(object) = object {
                        self.objects[object].note(used);
                    }
                } else {
                    keep.push((scope, used));
                }
            }
            if keep.is_empty() {
                self.early.remove(&name);
            } else {
                self.early.insert(name, keep);
            }
        }
    }

    /// Whether the scope of a use is the closing one or inside it.
    fn reaches(&self, mut scope: u64, closing: u64) -> bool {
        loop {
            if scope == closing {
                return true;
            }
            match self.parents.get(&scope) {
                Some(&parent) => scope = parent,
                None => return false,
            }
        }
    }

    /// Note the query at `span` for each object it names, also in an arm of a choice.
    pub(super) fn note_query(&mut self, argument: &Expression<'_>, span: (u32, u32)) {
        match unwrap_ts_wrappers(argument) {
            Expression::ConditionalExpression(choice) => {
                self.note_query(&choice.consequent, span);
                self.note_query(&choice.alternate, span);
            }
            Expression::LogicalExpression(logical) => {
                self.note_query(&logical.left, span);
                self.note_query(&logical.right, span);
            }
            Expression::Identifier(name) => {
                let place = self.place();
                self.note(name.name.as_str(), Use::Query(span, place));
                self.note(name.name.as_str(), Use::Harmless);
            }
            _ => {}
        }
    }
}

impl Object {
    pub(super) fn note(&mut self, used: Use) {
        match used {
            Use::Seen => self.seen += 1,
            Use::Harmless => self.seen -= 1,
            Use::Changed => self.changed = true,
            Use::Append(place) => self.writes.push((place, false)),
            Use::Replace(place) => self.writes.push((place, true)),
            Use::Query(span, place) => self.queries.push((span, place)),
        }
    }
}
