use super::expressions::receiver;
use super::instances::InstanceId;
use super::state::ANY_MEMBER;
use super::{Arguments, Cell, Evaluator, FixtureKey, Memo, Receiver, Site, TextId, Value, Values};
use crate::navigation::ir::{Expr, ExprId, Key};

impl Evaluator<'_> {
    fn add_field_type(&mut self, values: &mut Values, instance: InstanceId, name: TextId) {
        if values.is_known() || !self.uses_types() {
            return;
        }
        for class in self.ancestry(self.class_of(instance)).0 {
            let facts = self.facts_arc(class.0);
            for &(field, target, optional) in &facts.classes[class.1 as usize].field_types {
                if !self.text_matches(class.0, field, name) {
                    continue;
                }
                // An optional field can be absent. Its type can explain a write
                // from unknown code, but cannot establish that a write happened.
                if optional && !self.has_field_write(Receiver::Instance(instance), name) {
                    continue;
                }
                self.add_declared_type(values, (class.0, target));
            }
        }
    }

    pub(super) fn member(&mut self, objects: &Values, name: TextId) -> Values {
        let mut values = Values::default();
        for object in objects.iter() {
            let mut fields = Values::default();
            if let Some(receiver) = receiver(object) {
                fields.extend(&self.cell(Cell::Field(receiver, name)));
                fields.extend(&self.cell(Cell::Field(receiver, ANY_MEMBER)));
            }
            if let Value::Instance(instance) = object {
                self.add_field_type(&mut fields, instance, name);
            }
            values.extend(&fields);
            values.extend(&match object {
                Value::Instance(instance) => {
                    let class = self.class_of(instance);
                    self.class_member(class, name, false, Receiver::Instance(instance))
                }
                Value::Class(class) => self.class_member(class, name, true, Receiver::Class(class)),
                Value::Object(object) => self.object_member(object, name),
                Value::Module(module) => self.export(module, name),
                Value::Test(call, test) => self.test_member(call, test, name),
                Value::Fixtures(root, asking) => {
                    let overridden = asking.filter(|(_, asking)| *asking == name);
                    self.fixture(FixtureKey {
                        root,
                        level: overridden.map_or(root, |(level, _)| level),
                        name,
                        overridden: overridden.is_some(),
                    })
                }
                Value::Undefined | Value::Falsy => Values::default(),
                _ => Values::one(super::playwright::Handle::property(
                    object,
                    &self.texts[name as usize],
                )),
            });
        }
        if objects.is_empty() && self.assumes_unknown() {
            values.insert(Value::Unknown);
        }
        values
    }

    pub(super) fn object_member(&mut self, object: Site, name: TextId) -> Values {
        self.memoized(Memo::Property(object, name), |evaluator| {
            evaluator.read_property(object, name)
        })
    }

    fn read_property(&mut self, object: Site, name: TextId) -> Values {
        let mut values = Values::default();
        let mut closed = true;
        let Expr::Object(list) = self.expression(object.0, object.1) else {
            return Values::one(Value::Undefined);
        };
        let facts = self.facts_arc(object.0);
        let props = facts.properties(list);
        let (named_end, start, end, dynamic_end) = {
            let named_end = if props
                .last()
                .is_some_and(|(key, _)| matches!(key, Key::Named(_) | Key::Getter(_)))
            {
                props.len()
            } else {
                props.partition_point(|(key, _)| matches!(key, Key::Named(_) | Key::Getter(_)))
            };
            let target = self.texts[name as usize].as_str();
            let key_text = |key| match key {
                Key::Named(text) | Key::Getter(text) => facts.text(text),
                Key::Computed | Key::Spread | Key::Setter(_) => "",
            };
            let start = props[..named_end].partition_point(|&(key, _)| key_text(key) < target);
            let end = start
                + props[start..named_end].partition_point(|&(key, _)| key_text(key) == target);
            let dynamic_end = named_end
                + props[named_end..]
                    .partition_point(|(key, _)| matches!(key, Key::Computed | Key::Spread));
            (named_end, start, end, dynamic_end)
        };
        for &(key, value) in &props[start..end] {
            match key {
                Key::Named(_) => {
                    values.extend(&self.property(object, value));
                }
                Key::Getter(_) => {
                    values.extend(&self.getter(object, value));
                }
                Key::Computed | Key::Spread | Key::Setter(_) => {}
            }
        }
        for &(key, value) in &props[named_end..dynamic_end] {
            match key {
                Key::Computed => {
                    closed = false;
                    values.extend(&self.property(object, value));
                }
                Key::Spread => {
                    let spread = self.eval(object.0, value);
                    closed &= !spread.is_empty();
                    // A spread object without the name leaves it to the others.
                    values.extend(&self.member(&spread, name).defined());
                }
                Key::Named(_) | Key::Getter(_) | Key::Setter(_) => {}
            }
        }
        if values.is_empty() && closed {
            values.insert(Value::Undefined);
        }
        values
    }

    /// A property value. Its functions see the object as `this`.
    pub(super) fn property(&mut self, object: Site, value: ExprId) -> Values {
        bind(&self.eval(object.0, value), Receiver::Object(object))
    }

    pub(super) fn getter(&mut self, object: Site, value: ExprId) -> Values {
        let mut values = Values::default();
        for getter in self.eval(object.0, value).iter() {
            if let Value::Function(function, _) = getter {
                let receiver = Receiver::Object(object);
                values.extend(&self.invoke(function, receiver, &Arguments::unknown()));
            }
        }
        values
    }
}

/// Give a value's own functions a `this`.
fn bind(values: &Values, receiver: Receiver) -> Values {
    let mut bound = Values::default();
    for value in values.iter() {
        bound.insert(match value {
            Value::Function(function, Receiver::None) => Value::Function(function, receiver),
            value => value,
        });
    }
    bound
}
