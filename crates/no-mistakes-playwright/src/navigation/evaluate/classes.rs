use super::{Arguments, Cell, Evaluator, Receiver, Site, TextId, Value, Values};
use crate::navigation::ir::{Class, MemberKind, Text};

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

    fn member_at(&self, class: Site, index: usize) -> (bool, MemberKind, Text, u32) {
        let member = &self.facts(class.0).classes[class.1 as usize].members[index];
        (member.is_static, member.kind, member.name, member.function)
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
            for i in 0..self.facts(class.0).classes[class.1 as usize].members.len() {
                let (m_static, kind, m_name, function) = self.member_at(class, i);
                if m_static != is_static || kind == MemberKind::Setter {
                    continue;
                }
                // A computed name can be this one, but does not hide a base class.
                let named = self.text_id(class.0, m_name) == name;
                if named || m_name == Text::ANY_MEMBER {
                    values.extend(&self.read_method(class, function, kind, receiver));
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
            for i in 0..self.facts(class.0).classes[class.1 as usize].members.len() {
                let (m_static, kind, _, function) = self.member_at(class, i);
                if m_static == is_static && kind != MemberKind::Setter {
                    values.extend(&self.read_method(class, function, kind, receiver));
                }
            }
        }
        values
    }

    fn read_method(&mut self, class: Site, m_fn: u32, kind: MemberKind, rx: Receiver) -> Values {
        let function = self.own_function(class, m_fn, rx);
        if kind == MemberKind::Getter {
            self.invoke(function, rx, &Arguments::unknown())
        } else {
            Values::one(Value::Function(function, rx))
        }
    }

    pub(super) fn add_field_type(&mut self, values: &mut Values, class: Site, name: TextId) {
        if values.is_known() || !self.uses_types() {
            return;
        }
        for class in self.ancestry(class).0 {
            for i in 0..self.class(class).field_types.len() {
                let (field, target) = self.class(class).field_types[i];
                if self.text_id(class.0, field) == name {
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
