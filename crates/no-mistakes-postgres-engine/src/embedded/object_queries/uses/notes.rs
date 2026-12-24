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
        match self.scopes.iter().rev().find_map(|scope| scope.get(name)) {
            Some(Some(object)) => self.objects[*object].note(used),
            Some(None) => {}
            None => match self.early.get_mut(name) {
                Some(noted) => noted.push(used),
                None => {
                    self.early.insert(name.to_string(), vec![used]);
                }
            },
        }
    }

    /// Note the query at `span` for each object it names, also in an arm of a choice.
    pub(super) fn note_query(&mut self, argument: &Expression<'_>, span: (u32, u32)) {
        match unwrap_ts_wrappers(argument) {
            Expression::ConditionalExpression(choice) => {
                self.note_query(&choice.consequent, span);
                self.note_query(&choice.alternate, span);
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
