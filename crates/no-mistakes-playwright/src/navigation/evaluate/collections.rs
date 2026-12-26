use super::expressions::receiver;
use super::{Cell, Evaluator, Memo, Receiver, Site, TextId, Value, Values};
use crate::navigation::ir::{Expr, Key};

impl Evaluator<'_> {
    pub(super) fn indexed(&mut self, objects: &Values, index: &Values) -> Values {
        let mut values = Values::default();
        for index in index.iter() {
            let Value::Text(name) = index else {
                return self.members_of(objects);
            };
            for object in objects.iter() {
                values.extend(&match object {
                    Value::Array(array) => self.array_item(array, name),
                    object => self.member(&Values::one(object), name),
                });
            }
        }
        values
    }

    fn array_item(&mut self, array: Site, name: TextId) -> Values {
        let Expr::Array(items) = self.expression(array.0, array.1) else {
            return self.items(&Values::one(Value::Array(array)));
        };
        let items = self.list(array.0, items);
        let spreads = items
            .iter()
            .any(|item| matches!(self.expression(array.0, *item), Expr::Spread(_)));
        let index = self.texts[name as usize].parse::<usize>();
        let Some(index) = index.ok().filter(|_| !spreads) else {
            return self.items(&Values::one(Value::Array(array)));
        };
        let item = items.get(index).copied();
        // Items that a later write added have no known position.
        let mut values = self.cell(Cell::Items(array));
        match item {
            Some(item) => values.extend(&self.eval(array.0, item)),
            None => values.insert(Value::Undefined),
        };
        values
    }

    pub(super) fn new_array(&mut self, site: Site, items: &Values) -> Values {
        self.add(Cell::Items(site), items);
        Values::one(Value::Array(site))
    }

    /// The items of each array.
    pub(super) fn items(&mut self, arrays: &Values) -> Values {
        let mut values = Values::default();
        for array in arrays.iter() {
            values.extend(&match array {
                Value::Array(site) => {
                    self.memoized(Memo::Items(site), |evaluator| evaluator.items_of(site))
                }
                Value::Falsy => Values::default(),
                _ => Values::one(Value::Unknown),
            });
        }
        values
    }

    fn items_of(&mut self, site: Site) -> Values {
        let mut values = self.cell(Cell::Items(site));
        if let Expr::Array(items) = self.expression(site.0, site.1) {
            let facts = self.facts_arc(site.0);
            for item in facts.list(items) {
                values.extend(&match self.expression(site.0, *item) {
                    Expr::Spread(spread) => {
                        let spread = self.eval(site.0, spread);
                        self.items(&spread)
                    }
                    _ => self.eval(site.0, *item),
                });
            }
        }
        values
    }

    /// Everything a computed name can read, or unknown code can call.
    pub(super) fn members_of(&mut self, objects: &Values) -> Values {
        let mut values = Values::default();
        for object in objects.iter() {
            values.extend(&self.memoized(Memo::Members(object), |evaluator| {
                evaluator.all_members(object)
            }));
        }
        values
    }

    fn all_members(&mut self, object: Value) -> Values {
        let mut values = Values::default();
        if let Some(receiver) = receiver(object) {
            for name in self.field_names(receiver) {
                values.extend(&self.cell(Cell::Field(receiver, name)));
            }
        }
        values.extend(&match object {
            Value::Instance(instance) => {
                let class = self.class_of(instance);
                self.class_members(class, false, Receiver::Instance(instance))
            }
            Value::Class(class) => self.class_members(class, true, Receiver::Class(class)),
            Value::Object(object) => self.object_members(object),
            Value::Array(_) => self.items(&Values::one(object)),
            Value::Module(module) => self.exports(module),
            Value::Falsy => Values::default(),
            _ => Values::one(Value::Unknown),
        });
        values
    }

    fn object_members(&mut self, object: Site) -> Values {
        let mut values = Values::default();
        let Expr::Object(list) = self.expression(object.0, object.1) else {
            return values;
        };
        let facts = self.facts_arc(object.0);
        for &(key, value) in facts.properties(list) {
            values.extend(&match key {
                Key::Getter(_) => self.getter(object, value),
                Key::Spread => {
                    let spread = self.eval(object.0, value);
                    self.members_of(&spread)
                }
                Key::Named(_) | Key::Computed => self.property(object, value),
                Key::Setter(_) => Values::default(),
            });
        }
        values
    }
}
