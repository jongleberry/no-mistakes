use super::{Arguments, Cell, Evaluator, Receiver, Site, TextId, Value, Values};
use crate::navigation::ir::{Class, Member, MemberKind, Text};

impl Evaluator<'_> {
    pub(super) fn class(&self, (file, class): Site) -> &Class {
        &self.facts(file).classes[class as usize]
    }

    /// The class and its known base classes, nearest first. The flag tells
    /// whether a base is not known.
    pub(super) fn ancestry(&mut self, class: Site) -> (Vec<Site>, bool) {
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
        let class = self.declared_class(class);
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
        let mut values = Values::default();
        for class in classes {
            let mut found = false;
            let facts = self.facts_arc(class.0);
            for member in &facts.classes[class.1 as usize].members {
                if member.is_static != is_static || member.kind == MemberKind::Setter {
                    continue;
                }
                // A computed name can be this one, but does not hide a base class.
                let named = self.text_matches(class.0, member.name, name);
                if named || member.name == Text::ANY_MEMBER {
                    values.extend(&self.read_method(class, member, receiver));
                }
                found |= named;
            }
            if found {
                return values;
            }
        }
        if open {
            values.insert(Value::Unknown);
        }
        values
    }

    pub(super) fn class_members(
        &mut self,
        class: Site,
        is_static: bool,
        receiver: Receiver,
    ) -> Values {
        let mut values = Values::default();
        for class in self.ancestry(class).0 {
            let facts = self.facts_arc(class.0);
            for member in &facts.classes[class.1 as usize].members {
                if member.is_static == is_static && member.kind != MemberKind::Setter {
                    values.extend(&self.read_method(class, member, receiver));
                }
            }
        }
        values
    }

    fn read_method(&mut self, class: Site, member: &Member, receiver: Receiver) -> Values {
        let function = self.own_function(class, member.function, receiver);
        if member.kind == MemberKind::Getter {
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
            let facts = self.facts_arc(class.0);
            for &(field, target) in &facts.classes[class.1 as usize].field_types {
                if self.text_matches(class.0, field, name) {
                    self.add_declared_type(values, (class.0, target));
                }
            }
        }
    }

    /// `creator` is the `new` expression, when the analysis sees one.
    pub(super) fn construct(
        &mut self,
        classes: &Values,
        arguments: &Arguments,
        creator: Option<Site>,
    ) -> Values {
        let mut instances = Values::default();
        for class in classes.iter() {
            instances.insert(match class {
                Value::Class(class) => {
                    let instance = self.instance(class, creator);
                    if creator.is_some() {
                        let instance = Values::one(Value::Instance(instance));
                        self.add(Cell::Instances(class), &instance);
                    }
                    self.run_constructor(class, Receiver::Instance(instance), arguments);
                    Value::Instance(instance)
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
            let (instance, constructor) = {
                let lowered = self.class(class);
                (lowered.instance, lowered.constructor)
            };
            let fields = self.own_function(class, instance, receiver);
            self.invoke(fields, receiver, arguments);
            if let Some(constructor) = constructor {
                let constructor = self.own_function(class, constructor, receiver);
                self.invoke(constructor, receiver, arguments);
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
