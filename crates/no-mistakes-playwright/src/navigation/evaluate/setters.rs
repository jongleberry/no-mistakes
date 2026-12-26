//! Writes to a member, which can run a setter.

use super::expressions::receiver;
use super::state::ANY_MEMBER;
use super::{Arguments, Cell, Evaluator, Receiver, Site, TextId, Value, Values};
use crate::navigation::ir::{Expr, Key, MemberKind, Text};

impl Evaluator<'_> {
    /// `object.name = value`.
    pub(super) fn assign(&mut self, object: Value, name: TextId, values: &Values) {
        if matches!(object, Value::Fixtures(..))
            && (name == ANY_MEMBER || self.texts[name as usize] == "page")
        {
            self.has_base_override = true;
            return;
        }
        if let Value::Array(array) = object {
            self.add(Cell::Items(array), values);
            return;
        }
        let Some(receiver) = receiver(object) else {
            return;
        };
        let (setters, named) = match receiver {
            Receiver::Object(object) => self.object_setters(object, name),
            Receiver::Class(class) => self.class_setters(class, true, receiver, name),
            Receiver::Instance(instance) => {
                self.class_setters(self.class_of(instance), false, receiver, name)
            }
            Receiver::None => (Vec::new(), false),
        };
        // A setter of this name takes the value, so there is no field to read.
        if !named {
            self.add(Cell::Field(receiver, name), values);
        }
        let arguments = Arguments {
            given: vec![values.clone()],
            missing: Values::one(Value::Undefined),
        };
        for setter in setters {
            self.invoke(setter, receiver, &arguments);
        }
    }

    /// The setters a write can run, and whether one has exactly this name.
    fn class_setters(
        &mut self,
        class: Site,
        is_static: bool,
        receiver: Receiver,
        name: TextId,
    ) -> (Vec<Site>, bool) {
        let mut setters = Vec::new();
        for class in self.ancestry(class).0 {
            let facts = self.facts_arc(class.0);
            for member in &facts.classes[class.1 as usize].members {
                if member.kind != MemberKind::Setter || member.is_static != is_static {
                    continue;
                }
                let named = self.text_matches(class.0, member.name, name);
                if named || member.name == Text::ANY_MEMBER || name == ANY_MEMBER {
                    setters.push(self.own_function(class, member.function, receiver));
                }
                // The nearest class with this setter hides the ones of its bases.
                if named && name != ANY_MEMBER {
                    return (setters, true);
                }
            }
        }
        (setters, false)
    }

    fn object_setters(&mut self, object: Site, name: TextId) -> (Vec<Site>, bool) {
        let mut setters = Vec::new();
        let mut found = false;
        let Expr::Object(list) = self.expression(object.0, object.1) else {
            return (setters, false);
        };
        let facts = self.facts_arc(object.0);
        for &(key, value) in facts.properties(list) {
            let Key::Setter(key) = key else {
                continue;
            };
            let named = self.text_matches(object.0, key, name);
            if named || key == Text::ANY_MEMBER || name == ANY_MEMBER {
                found |= named && name != ANY_MEMBER;
                for setter in self.eval(object.0, value).iter() {
                    if let Value::Function(setter, _) = setter {
                        setters.push(setter);
                    }
                }
            }
        }
        (setters, found)
    }
}
