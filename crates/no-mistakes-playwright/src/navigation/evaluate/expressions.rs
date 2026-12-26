use super::{Cell, Evaluator, FileId, Memo, Receiver, Site, Value, Values};
use crate::navigation::ir::{entries, Expr, ExprId, List, VariableId};

/// How many texts one concatenation can produce.
const TEXTS: usize = 32;
/// Stands for one unreadable part of a path. Route matching reads it as a
/// dynamic segment, like the `${id}` of a template literal in a spec.
pub(super) const UNREADABLE_PART: &str = "${}";

impl Evaluator<'_> {
    pub(super) fn compute(&mut self, file: FileId, id: ExprId, expression: Expr) -> Values {
        match expression {
            Expr::Variable(variable) => self.variable(file, variable),
            Expr::Import(specifier, name) => {
                let specifier = self.text_id(file, specifier);
                let name = self.text_id(file, name);
                self.import(file, specifier, name)
            }
            Expr::Namespace(specifier) => {
                let specifier = self.text_id(file, specifier);
                self.import_namespace(file, specifier)
            }
            Expr::Concat(parts) => self.concat(file, parts),
            Expr::Spread(value) => {
                self.eval(file, value);
                Values::one(Value::Unknown)
            }
            Expr::Elements(items) => {
                let items = self.eval(file, items);
                self.items(&items)
            }
            Expr::Class(class) => {
                let statics = self.facts(file).classes[class as usize].statics;
                let receiver = Receiver::Class((file, class));
                self.invoke((file, statics), receiver, &super::Arguments::unknown());
                Values::one(Value::Class((file, class)))
            }
            Expr::New(callee, arguments) => {
                let classes = self.eval(file, callee);
                let arguments = self.arguments(file, arguments);
                self.construct(&classes, &arguments, Some((file, id)))
            }
            Expr::Call(callee, arguments) => self.call((file, id), callee, arguments),
            Expr::Member(object, name) => {
                if let Expr::Super(class, this) = self.expression(file, object) {
                    let name = self.text_id(file, name);
                    return self.super_member((file, class), (file, this), name);
                }
                let objects = self.eval(file, object);
                let name = self.text_id(file, name);
                self.member(&objects, name)
            }
            Expr::Index(object, index) => {
                let objects = self.eval(file, object);
                let index = self.eval(file, index);
                self.indexed(&objects, &index)
            }
            Expr::Union(options) => {
                let mut values = Values::default();
                let facts = self.facts_arc(file);
                for option in facts.list(options) {
                    values.extend(&self.eval(file, *option));
                }
                values
            }
            Expr::Logical(operator, left, right) => {
                let left = self.eval(file, left);
                let right = self.eval(file, right);
                self.logical(operator, &left, right)
            }
            Expr::Default(value, default) => {
                let values = self.eval(file, value);
                let default = self.eval(file, default);
                self.with_default(&values, &default)
            }
            Expr::Typed(value, target) => {
                let mut values = self.eval(file, value);
                self.add_declared_type(&mut values, (file, target));
                values
            }
            Expr::FixturePageWrite(target) => {
                let objects = self.eval(file, target);
                self.has_base_override |= objects
                    .iter()
                    .any(|value| matches!(value, Value::Fixtures(..)));
                Values::default()
            }
            Expr::Assign(object, name, value) => {
                let objects = self.eval(file, object);
                let values = self.eval(file, value);
                let name = self.text_id(file, name);
                for object in objects.iter() {
                    self.assign(object, name, &values);
                }
                values
            }
            // `eval` answers the other forms itself.
            _ => Values::one(Value::Unknown),
        }
    }

    fn variable(&mut self, file: FileId, variable: VariableId) -> Values {
        let file = self.variable_file(file, variable);
        self.memoized(Memo::Variable((file, variable)), |evaluator| {
            let facts = evaluator.facts_arc(file);
            let definitions = entries(&facts.definitions, variable);
            let mut values = Values::default();
            if definitions.len() == 0 {
                values.insert(Value::Undefined);
            }
            for definition in definitions {
                values.extend(&evaluator.eval(file, definition));
            }
            for target in entries(&facts.variable_types, variable) {
                evaluator.add_declared_type(&mut values, (file, target));
            }
            values
        })
    }

    /// Use a declared class or Playwright type when nothing else explains a value.
    pub(super) fn add_declared_type(&mut self, values: &mut Values, target: Site) {
        if values.is_known() || !self.uses_types() {
            return;
        }
        for target in self.eval(target.0, target.1).iter() {
            match target {
                // The value can be an instance the spec creates elsewhere, or one
                // that the analysis does not see.
                Value::Class(class) => {
                    let unknown = super::Arguments::unknown();
                    values.extend(&self.construct(&Values::one(target), &unknown, None));
                    values.extend(&self.cell(Cell::Instances(class)));
                }
                Value::PageType => {
                    values.insert(Value::Page);
                }
                _ => {}
            }
        }
    }

    fn concat(&mut self, file: FileId, parts: List) -> Values {
        let mut texts = vec![String::new()];
        let facts = self.facts_arc(file);
        for part in facts.list(parts) {
            let options = self.eval(file, *part);
            if options.is_empty() && !self.assumes_unknown() {
                return Values::default();
            }
            let mut options: Vec<_> = options
                .iter()
                .map(|value| match value {
                    Value::Text(text) => self.texts[text as usize].as_str(),
                    // `${tab && `/${tab}`}`: only an empty text makes a useful path.
                    Value::Falsy => "",
                    _ => UNREADABLE_PART,
                })
                .collect();
            if options.is_empty() || texts.len() * options.len() > TEXTS {
                options = vec![UNREADABLE_PART];
            }
            options.dedup();
            texts = texts
                .iter()
                .flat_map(|text| options.iter().map(move |option| format!("{text}{option}")))
                .collect();
        }
        let mut values = Values::default();
        for text in texts {
            // An unreadable start can be a host, so nothing after it is a path.
            values.insert(if text.starts_with(UNREADABLE_PART) {
                Value::Unknown
            } else {
                Value::Text(self.intern(&text))
            });
        }
        values
    }
}

/// Where a member write on this value is stored.
pub(super) fn receiver(value: Value) -> Option<Receiver> {
    match value {
        Value::Class(site) => Some(Receiver::Class(site)),
        Value::Instance(instance) => Some(Receiver::Instance(instance)),
        Value::Object(site) => Some(Receiver::Object(site)),
        _ => None,
    }
}
