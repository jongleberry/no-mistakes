use super::state::ANY_MEMBER;
use super::{Arguments, Cell, Evaluator, FixtureKey, Memo, Site, Value, Values};
use crate::navigation::ir::{Expr, ExprId, Key};

impl Evaluator<'_> {
    /// The value of a fixture. Running it is what makes its code reachable.
    pub(super) fn fixture(&mut self, key: FixtureKey) -> Values {
        self.memoized(Memo::Fixture(key), |evaluator| {
            let options = evaluator.cell(Cell::Option(key.name));
            let mut values = evaluator.provide(&options, key);
            let Some(level) = key.level else {
                use super::playwright::Handle;
                let fixture = match evaluator.texts[key.name as usize].as_str() {
                    "page" => Value::Page,
                    "browser" => Value::Playwright(Handle::Browser),
                    "context" => Value::Playwright(Handle::Context),
                    "request" => Value::Playwright(Handle::Client),
                    "playwright" => Value::Playwright(Handle::Namespace),
                    _ => return values,
                };
                values.insert(fixture);
                return values;
            };
            let mut declared = Values::default();
            if &*evaluator.texts[key.name as usize] == "page"
                && !evaluator.cell(Cell::PageOverride(level)).is_empty()
            {
                values.insert(Value::UnknownBase);
            }
            if !key.overridden || options.is_known() {
                for definition in evaluator.definitions(level).iter() {
                    if let Value::Object(object) = definition {
                        declared.extend(&evaluator.object_member(object, key.name));
                    }
                }
                values.extend(&evaluator.provide(&declared, key));
            }
            if !declared.is_known() {
                for parent in evaluator.cell(Cell::Parents(level)).iter() {
                    let level = match parent {
                        Value::Test(_, level) => level,
                        _ => {
                            values.insert(Value::Unknown);
                            None
                        }
                    };
                    values.extend(&evaluator.fixture(FixtureKey {
                        level,
                        overridden: false,
                        ..key
                    }));
                }
            }
            values
        })
    }

    /// The objects passed to `test.extend`.
    fn definitions(&mut self, test: Site) -> Values {
        let Expr::Call(callee, arguments) = self.expression(test.0, test.1) else {
            return Values::default();
        };
        let definitions = self.list(test.0, arguments).first();
        match (self.expression(test.0, callee), definitions) {
            (Expr::Member(_, name), Some(definitions))
                if self.facts(test.0).text(name) == "extend" =>
            {
                self.eval(test.0, *definitions)
            }
            _ => Values::default(),
        }
    }

    fn provide(&mut self, definitions: &Values, key: FixtureKey) -> Values {
        let mut values = Values::default();
        for definition in definitions.iter() {
            // `[value, { scope, auto, option }]`
            let options = match definition {
                Value::Array(array) => self.fixture_options(array).and(self.tuple_item(array, 0)),
                _ => None,
            };
            let definition = match (definition, options) {
                (Value::Array(array), Some(value)) => self.eval(array.0, value),
                _ => Values::one(definition),
            };
            for definition in definition.iter() {
                values.extend(&self.provide_one(definition, key));
            }
        }
        values
    }

    fn provide_one(&mut self, definition: Value, key: FixtureKey) -> Values {
        match definition {
            Value::Function(function, receiver) => {
                let arguments = Arguments {
                    given: vec![
                        Values::one(Value::Fixtures(key.root, Some((key.level, key.name)))),
                        Values::one(Value::Use(key.level, key.name)),
                    ],
                    missing: Values::one(Value::Unknown),
                };
                self.invoke(function, receiver, &arguments);
                self.cell(Cell::Fixture(key.level, key.name))
            }
            Value::Undefined => Values::default(),
            value => Values::one(value),
        }
    }

    /// The options of a `[value, options]` fixture.
    fn fixture_options(&mut self, array: Site) -> Option<Values> {
        let options = self.tuple_item(array, 1)?;
        let options = self.eval(array.0, options);
        let is_object = |option| matches!(option, Value::Object(_) | Value::Unknown);
        let is_tuple = options.iter().any(is_object);
        is_tuple.then_some(options)
    }

    fn tuple_item(&self, array: Site, index: usize) -> Option<ExprId> {
        match self.expression(array.0, array.1) {
            Expr::Array(items) => self.list(array.0, items).get(index).copied(),
            _ => None,
        }
    }

    pub(super) fn run_automatic_fixtures(&mut self, test: Site) {
        self.memoized_discard(Memo::AutoFixtures(test), |evaluator| {
            let mut tests = vec![test];
            let mut next = 0;
            while let Some(&current) = tests.get(next) {
                next += 1;
                let mut objects: Vec<_> = evaluator.definitions(current).iter().collect();
                let mut obj_next = 0;
                while let Some(&object) = objects.get(obj_next) {
                    obj_next += 1;
                    let Value::Object(object) = object else {
                        continue;
                    };
                    let Expr::Object(list) = evaluator.expression(object.0, object.1) else {
                        continue;
                    };
                    let facts = evaluator.facts_arc(object.0);
                    for &(key, value) in facts.properties(list) {
                        let value = (object.0, value);
                        match key {
                            Key::Named(name) if evaluator.is_automatic(value) => {
                                let name = evaluator.text_id(object.0, name);
                                evaluator.fixture(FixtureKey {
                                    root: Some(test),
                                    level: Some(test),
                                    name,
                                    overridden: false,
                                });
                            }
                            Key::Computed if evaluator.is_automatic(value) => {
                                evaluator.fixture(FixtureKey {
                                    root: Some(test),
                                    level: Some(test),
                                    name: ANY_MEMBER,
                                    overridden: false,
                                });
                            }
                            Key::Spread => {
                                for spread in evaluator.eval(value.0, value.1).iter() {
                                    if !objects.contains(&spread) {
                                        objects.push(spread);
                                    }
                                }
                            }
                            Key::Named(_) | Key::Computed | Key::Getter(_) | Key::Setter(_) => {}
                        }
                    }
                }
                for parent in evaluator.cell(Cell::Parents(current)).iter() {
                    // An opaque parent can override the inherited base.
                    evaluator.has_base_override |= matches!(parent, Value::Unknown);
                    if let Value::Test(_, Some(parent)) = parent {
                        if !tests.contains(&parent) {
                            tests.push(parent);
                        }
                    }
                }
            }
            Values::default()
        });
    }
}

#[path = "automatic_fixtures.rs"]
mod automatic;
