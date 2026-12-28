use super::state::ANY_MEMBER;
use super::values::TestCall;
use super::{Arguments, Cell, Evaluator, Site, TextId, Value, Values};
use crate::navigation::ir::{entries, Expr, Key, Text};
use crate::playwright_urls::overrides_project_page;

impl Evaluator<'_> {
    /// Follow opaque registration bindings through local aliases. A receiver
    /// like server.use is not itself a test registration.
    pub(super) fn opaque_test(
        &self,
        file: super::FileId,
        callee: Expr,
        arguments: &Arguments,
    ) -> bool {
        if arguments.given.len() < 2
            || !arguments
                .from(1)
                .iter()
                .any(|value| matches!(value, Value::Function(..)))
        {
            return false;
        }
        let mut pending = vec![(file, callee)];
        let mut seen = no_mistakes_ts_facts::fx::fx_set();
        while let Some((file, expression)) = pending.pop() {
            match expression {
                Expr::Member(object, name)
                    if self.facts(file).text(name) == "test"
                        || crate::test_calls::is_test_modifier(self.facts(file).text(name)) =>
                {
                    pending.push((file, self.expression(file, object)));
                }
                Expr::Variable(variable) => {
                    let origin = self.variable_file(file, variable);
                    if seen.insert((origin, variable)) {
                        pending.extend(
                            entries(&self.facts(origin).definitions, variable)
                                .map(|id| (origin, self.expression(origin, id))),
                        );
                    }
                }
                Expr::Import(..) | Expr::Namespace(_) => return true,
                // Destructuring a required namespace lowers to a member of a
                // call. The open registration alone cannot prove its options.
                Expr::Call(target, _) => {
                    pending.push((file, self.expression(file, target)));
                }
                Expr::Global(name)
                    if matches!(self.facts(file).text(name), "require" | "import") =>
                {
                    return true
                }
                _ => {}
            }
        }
        false
    }

    pub(super) fn call_test(
        &mut self,
        site: Site,
        kind: TestCall,
        test: Option<Site>,
        arguments: &Arguments,
    ) -> Values {
        match kind {
            TestCall::Skip => Values::one(Value::Undefined),
            TestCall::Extend => {
                let (_, overrides) = self.fixture_properties(arguments.get(0));
                if overrides {
                    self.add(Cell::PageOverride(site), &Values::one(Value::UnknownBase));
                }
                let parent = Values::one(Value::Test(TestCall::Run, test));
                self.add(Cell::Parents(site), &parent);
                Values::one(Value::Test(TestCall::Run, Some(site)))
            }
            TestCall::UseOptions => {
                let (properties, overrides) = self.fixture_properties(arguments.get(0));
                self.has_base_override |= overrides;
                for (name, value) in properties {
                    let name = name.map_or(ANY_MEMBER, |name| self.text_id(value.0, name));
                    let values = self.eval(value.0, value.1);
                    self.add(Cell::Option(name), &values);
                }
                Values::one(Value::Undefined)
            }
            TestCall::Run => {
                let fixtures = Arguments {
                    given: vec![Values::one(Value::Fixtures(test, None))],
                    missing: Values::one(Value::Unknown),
                };
                let values = self.call_functions(&arguments.from(0), &fixtures);
                if let Some(test) = test {
                    self.run_automatic_fixtures(test);
                }
                values
            }
        }
    }

    /// The fixtures or options that these objects define, also through a spread.
    fn fixture_properties(&mut self, objects: Values) -> (Vec<(Option<Text>, Site)>, bool) {
        let mut overrides = objects.is_empty();
        let mut objects: Vec<_> = objects.iter().collect();
        let mut found = Vec::new();
        let mut next = 0;
        while let Some(&object) = objects.get(next) {
            next += 1;
            let Value::Object(object) = object else {
                overrides = true;
                continue;
            };
            let Expr::Object(list) = self.expression(object.0, object.1) else {
                continue;
            };
            let facts = self.facts_arc(object.0);
            for &(key, value) in facts.properties(list) {
                let value = (object.0, value);
                match key {
                    Key::Named(name) => {
                        overrides |= overrides_project_page(self.facts(object.0).text(name));
                        // Keep extended fixtures lazy. Only test.use needs
                        // evaluator-wide text ids for its option cells.
                        found.push((Some(name), value));
                    }
                    Key::Computed => {
                        overrides = true;
                        found.push((None, value));
                    }
                    Key::Spread => {
                        let spreads = self.eval(value.0, value.1);
                        overrides |= spreads.is_empty();
                        for spread in spreads.iter() {
                            if !objects.contains(&spread) {
                                objects.push(spread);
                            }
                        }
                    }
                    Key::Getter(name) | Key::Setter(name) => {
                        overrides |= overrides_project_page(self.facts(object.0).text(name));
                    }
                }
            }
        }
        (found, overrides)
    }

    pub(super) fn test_member(&self, call: TestCall, test: Option<Site>, name: TextId) -> Values {
        Values::one(match (call, &*self.texts[name as usize]) {
            (TestCall::Skip, _) => Value::Test(TestCall::Skip, test),
            (TestCall::Run, "skip" | "fixme" | "afterEach" | "afterAll") => {
                Value::Test(TestCall::Skip, test)
            }
            (TestCall::Run, "extend") => Value::Test(TestCall::Extend, test),
            (TestCall::Run, "use") => Value::Test(TestCall::UseOptions, test),
            (TestCall::Run, name) if crate::test_calls::is_test_modifier(name) => {
                Value::Test(TestCall::Run, test)
            }
            // A package can add functions that also pass the fixtures on, such as
            // `const { Given } = createBdd(test)`.
            (TestCall::Run, _) if test.is_some() => {
                let mut values = Values::one(Value::Unknown);
                values.insert(Value::Test(TestCall::Run, test));
                return values;
            }
            _ => Value::Unknown,
        })
    }
}
