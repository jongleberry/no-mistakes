//! Writes to a member, which can run a setter.

use super::expressions::receiver;
use super::state::ANY_MEMBER;
use super::{Arguments, Cell, Evaluator, Receiver, Site, TextId, Value, Values};
use crate::navigation::ir::{Key, MemberKind, Text};

impl Evaluator<'_> {
    /// `object.name = value`.
    pub(super) fn assign(&mut self, object: Value, name: TextId, values: &Values) {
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
            let count = self.facts(class.0).classes[class.1 as usize].members.len();
            for i in 0..count {
                let (member_kind, member_is_static, member_name, member_fn) = {
                    let m = &self.facts(class.0).classes[class.1 as usize].members[i];
                    (m.kind, m.is_static, m.name, m.function)
                };
                if member_kind != MemberKind::Setter || member_is_static != is_static {
                    continue;
                }
                let named = self.text_id(class.0, member_name) == name;
                if named || member_name == Text::ANY_MEMBER || name == ANY_MEMBER {
                    setters.push(self.own_function(class, member_fn, receiver));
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
        let crate::navigation::ir::Expr::Object(properties) =
            self.facts(object.0).expressions[object.1 as usize]
        else {
            return (setters, false);
        };
        for i in properties.start as usize..properties.end as usize {
            let (key, value) = self.facts(object.0).properties[i];
            let Key::Setter(key) = key else {
                continue;
            };
            let named = self.text_id(object.0, key) == name;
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
