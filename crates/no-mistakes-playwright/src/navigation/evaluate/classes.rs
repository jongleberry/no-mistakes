use super::{Arguments, Cell, Evaluator, Receiver, Site, TextId, Value, Values};
use crate::navigation::ir::{Class, Text};

impl<'m> Evaluator<'m> {
    fn class(&self, (file, class): Site) -> &'m Class {
        &self.facts(file).classes[class as usize]
    }

    /// The class and its known base classes, nearest first. The flag tells
    /// whether a base is not known.
    fn ancestry(&mut self, class: Site) -> (Vec<Site>, bool) {
        let mut classes = vec![class];
        let mut open = false;
        let mut next = 0;
        while let Some(&class) = classes.get(next) {
            next += 1;
            let bases = self.bases(class);
            open |= self.class(class).heritage.is_some() && self.is_open(&bases);
            for base in bases.iter() {
                if let Value::Class(base) = base {
                    if !classes.contains(&base) {
                        classes.push(base);
                    }
                }
            }
        }
        (classes, open)
    }

    fn bases(&mut self, class: Site) -> Values {
        match self.class(class).heritage {
            Some(heritage) => self.eval(class.0, heritage),
            None => Values::default(),
        }
    }

    pub(super) fn class_member(
        &mut self,
        class: Site,
        name: TextId,
        is_static: bool,
        receiver: Receiver,
    ) -> Values {
        let (classes, open) = self.ancestry(class);
        for class in classes {
            let mut values = Values::default();
            for member in &self.class(class).members {
                let named =
                    member.name == Text::ANY_MEMBER || self.text_id(class.0, member.name) == name;
                if named && member.is_static == is_static {
                    let function = (class.0, member.function);
                    values.extend(&self.read_method(function, member.getter, receiver));
                }
            }
            if !values.is_empty() {
                return values;
            }
        }
        if open {
            Values::one(Value::Unknown)
        } else {
            Values::default()
        }
    }

    pub(super) fn class_members(
        &mut self,
        class: Site,
        is_static: bool,
        receiver: Receiver,
    ) -> Values {
        let mut values = Values::default();
        for class in self.ancestry(class).0 {
            for member in &self.class(class).members {
                if member.is_static == is_static {
                    let function = (class.0, member.function);
                    values.extend(&self.read_method(function, member.getter, receiver));
                }
            }
        }
        values
    }

    fn read_method(&mut self, function: Site, getter: bool, receiver: Receiver) -> Values {
        if getter {
            self.invoke(function, receiver, &Arguments::unknown())
        } else {
            Values::one(Value::Function(function, receiver))
        }
    }

    pub(super) fn add_field_type(&mut self, values: &mut Values, class: Site, name: TextId) {
        if values.is_known() || !self.uses_types() {
            return;
        }
        for class in self.ancestry(class).0 {
            for &(field, target) in &self.class(class).field_types {
                if self.text_id(class.0, field) == name {
                    self.add_declared_type(values, (class.0, target));
                }
            }
        }
    }

    pub(super) fn construct(&mut self, classes: &Values, arguments: &Arguments) -> Values {
        let mut instances = Values::default();
        for class in classes.iter() {
            instances.insert(match class {
                Value::Class(class) => {
                    self.run_constructor(class, Receiver::Instance(class), arguments);
                    Value::Instance(class)
                }
                _ => Value::Unknown,
            });
        }
        if self.is_open(classes) {
            self.escape_arguments(arguments);
        }
        instances
    }

    /// Run field initializers and the constructor. A class without its own
    /// constructor passes the arguments to its base.
    fn run_constructor(&mut self, class: Site, receiver: Receiver, arguments: &Arguments) {
        for class in self.ancestry(class).0 {
            let lowered = self.class(class);
            self.invoke((class.0, lowered.instance), receiver, arguments);
            if let Some(constructor) = lowered.constructor {
                self.invoke((class.0, constructor), receiver, arguments);
                return;
            }
        }
    }

    /// `super(...)` in a constructor.
    pub(super) fn call_super(&mut self, class: Site, this: Site, arguments: &Arguments) {
        let bases = self.bases(class);
        for this in self.cell(Cell::This(this)).iter() {
            let Some(receiver) = super::expressions::receiver(this) else {
                continue;
            };
            for base in bases.iter() {
                if let Value::Class(base) = base {
                    self.run_constructor(base, receiver, arguments);
                }
            }
        }
        if self.is_open(&bases) {
            self.escape_arguments(arguments);
        }
    }

    /// `super.name`, read from the base classes with the current `this`.
    pub(super) fn super_member(&mut self, class: Site, this: Site, name: TextId) -> Values {
        let mut values = Values::default();
        for this in self.cell(Cell::This(this)).iter() {
            let Some(receiver) = super::expressions::receiver(this) else {
                continue;
            };
            let is_static = matches!(receiver, Receiver::Class(_));
            for base in self.bases(class).iter() {
                values.extend(&match base {
                    Value::Class(base) => self.class_member(base, name, is_static, receiver),
                    _ => Values::one(Value::Unknown),
                });
            }
        }
        values
    }
}
