use super::expressions::receiver;
use super::state::ANY_MEMBER;
use super::{Arguments, Cell, Evaluator, FixtureKey, Memo, Receiver, Site, TextId, Value, Values};
use crate::navigation::ir::{Expr, ExprId, Key};

impl<'m> Evaluator<'m> {
    pub(super) fn member(&mut self, objects: &Values, name: TextId) -> Values {
        let mut values = Values::default();
        for object in objects.iter() {
            let mut fields = Values::default();
            if let Some(receiver) = receiver(object) {
                fields.extend(&self.cell(Cell::Field(receiver, name)));
                fields.extend(&self.cell(Cell::Field(receiver, ANY_MEMBER)));
            }
            if let Value::Instance(instance) = object {
                self.add_field_type(&mut fields, self.class_of(instance), name);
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
                _ => Values::one(Value::Unknown),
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
        for &(key, value) in self.properties(object) {
            match key {
                Key::Named(key) if self.text_id(object.0, key) == name => {
                    values.extend(&self.property(object, value));
                }
                Key::Getter(key) if self.text_id(object.0, key) == name => {
                    values.extend(&self.getter(object, value));
                }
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

    pub(super) fn properties(&self, (file, id): Site) -> &'m [(Key, ExprId)] {
        match self.expression(file, id) {
            Expr::Object(properties) => self.facts(file).properties(properties),
            _ => &[],
        }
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
